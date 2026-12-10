//! Dependency-aware layout reuse for a published projection.
//!
//! The cache owns one [`LayoutTree`] across projections. A node's box stays
//! valid while every input the solver read for it is unchanged:
//!
//! - its [`LayoutStyle`](faceta_core::view::LayoutStyle), which covers size,
//!   padding, gap, flex and grid properties, absolute placement, scroll offset
//!   and clipping,
//! - its parent and its ordered children,
//! - the viewport,
//! - what its text measures: rich text content, the accessible name, and the
//!   typography of [`Style::text`](faceta_style::Style::text),
//! - a measurement generation the caller bumps when fonts or a presentation
//!   scale change, since shaping depends on them.
//!
//! Paint-only style fields (colors, borders, shadows, gradients, opacity,
//! corner radius) are deliberately absent from the key: changing them must not
//! invalidate layout. The cache never becomes an authority. [`layout`] is the
//! reference solve, and dropping the cache reproduces it exactly.

use std::collections::BTreeMap;

use faceta_core::{
    identity::NodeId,
    runtime::Snapshot,
    view::{NodeSnapshot, RichText},
};
use faceta_layout::{
    Bounds, LayoutError, LayoutItem, LayoutResult, LayoutTree, Length, Size, SolveWork,
};
use faceta_style::TextStyle;

use super::{MeasureError, layout::measure_node};

/// One node's layout-affecting inputs at the time it was solved.
#[derive(Clone, Debug, PartialEq)]
struct Entry {
    layout: faceta_core::view::LayoutStyle,
    parent: Option<NodeId>,
    children: Vec<NodeId>,
    viewport: Size<Length>,
    content: Option<RichContent>,
    name: String,
    text: Option<TextStyle>,
    generation: u64,
}

/// Comparable rich text: the text and style of each span.
#[derive(Clone, Debug, PartialEq)]
struct RichContent(Vec<(String, TextStyle)>);

impl RichContent {
    fn of(content: Option<&RichText>) -> Option<Self> {
        content.map(|rich| {
            Self(
                rich.spans()
                    .iter()
                    .map(|span| (span.text().to_owned(), *span.style()))
                    .collect(),
            )
        })
    }
}

/// What one layout pass actually did.
///
/// The counters come from the solver's own dirty marks and measurement calls,
/// so a node is never reported as reused when the solver processed it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LayoutWork {
    /// Nodes the solver laid out again.
    pub computed: usize,
    /// Nodes whose cached layout the solver kept.
    pub reused: usize,
    /// Leaf measurements performed.
    pub measured: usize,
    /// Whether the solver executed at all.
    pub solver_ran: bool,
}

impl From<SolveWork> for LayoutWork {
    fn from(work: SolveWork) -> Self {
        Self {
            computed: work.computed,
            reused: work.reused,
            measured: work.measured,
            solver_ran: work.solver_ran,
        }
    }
}

/// A layout cache keyed by retained node.
pub struct LayoutCache {
    tree: LayoutTree<NodeId>,
    entries: BTreeMap<NodeId, Entry>,
    generation: u64,
}

impl LayoutCache {
    /// Creates an empty cache.
    pub fn new() -> Self {
        Self {
            tree: LayoutTree::new(),
            entries: BTreeMap::new(),
            generation: 0,
        }
    }

    /// Returns the measurement generation the cache is keyed on.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Records that fonts or the presentation scale changed.
    ///
    /// Every node is laid out again on the next solve.
    pub fn set_generation(&mut self, generation: u64) {
        self.generation = generation;
    }

    /// Reports which nodes need layout for a new projection.
    ///
    /// A node is dirty when it is new, when a layout-affecting input changed,
    /// or when an ancestor is dirty. A paint-only change marks nothing.
    pub fn invalidated(&self, snapshot: &Snapshot, viewport: Size<Length>) -> Vec<NodeId> {
        let nodes = snapshot.nodes();
        let children = children_of(nodes);
        let mut dirty = Vec::new();
        for node in nodes {
            let entry = self.entries.get(&node.id());
            let changed = entry.is_none_or(|entry| {
                entry.layout != *node.layout()
                    || entry.parent != node.parent()
                    || entry.viewport != viewport
                    || entry.generation != self.generation
                    || entry.content != RichContent::of(node.content())
                    || entry.text != node.style().text
                    || entry.name != name_of(node)
                    || entry.children != children.get(&node.id()).cloned().unwrap_or_default()
            });
            let inherited = node.parent().is_some_and(|parent| dirty.contains(&parent));
            if changed || inherited {
                dirty.push(node.id());
            }
        }
        dirty
    }

    /// Solves a projection, reusing every box that is still valid.
    ///
    /// # Errors
    ///
    /// Propagates the layout error of a full solve.
    pub fn solve(
        &mut self,
        snapshot: &Snapshot,
        viewport: Size<Length>,
    ) -> Result<(LayoutResult<NodeId>, LayoutWork), LayoutError<MeasureError>> {
        self.sync(snapshot)?;
        for node in snapshot.nodes() {
            if self.intrinsic_changed(node) {
                self.tree
                    .mark_measured(node.id())
                    .map_err(LayoutError::from_infallible)?;
            }
        }
        let lookup: BTreeMap<NodeId, &NodeSnapshot> = snapshot
            .nodes()
            .iter()
            .map(|node| (node.id(), node))
            .collect();
        let (result, work) = self.tree.solve(viewport, |id, measure| {
            let node = lookup.get(&id).ok_or(MeasureError::MissingNode)?;
            measure_node(node, measure)
        })?;
        let result = crate::scroll(snapshot.nodes(), &result);
        self.record(snapshot, viewport);
        Ok((result, work.into()))
    }

    /// Returns a cached box, which is only valid for an unchanged node.
    ///
    /// The box is the solver's own, before scroll translation.
    pub fn bounds(&self, node: NodeId) -> Option<Bounds> {
        self.tree.bounds(node)
    }

    /// Returns how many nodes are cached.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Reports whether nothing is cached.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Reports whether what a node measures changed since it was recorded.
    ///
    /// A layout style change is written by the tree itself, so only the inputs
    /// that reach the solver through measurement are reported here.
    fn intrinsic_changed(&self, node: &NodeSnapshot) -> bool {
        let Some(entry) = self.entries.get(&node.id()) else {
            return false;
        };
        entry.generation != self.generation
            || entry.content != RichContent::of(node.content())
            || entry.text != node.style().text
            || entry.name != name_of(node)
    }

    fn sync(&mut self, snapshot: &Snapshot) -> Result<(), LayoutError<MeasureError>> {
        let items = snapshot.nodes().iter().map(|node| LayoutItem {
            id: node.id(),
            parent: node.parent(),
            style: node.layout(),
        });
        self.tree
            .sync(items)
            .map_err(LayoutError::from_infallible)?;
        Ok(())
    }

    /// Records the projection the tree now holds.
    ///
    /// An entry whose inputs are unchanged is kept as it is. Rebuilding every
    /// entry would cost the same as a solve for a projection that did not
    /// change, which is exactly the case this cache exists to make cheap.
    fn record(&mut self, snapshot: &Snapshot, viewport: Size<Length>) {
        let children = children_of(snapshot.nodes());
        let mut entries = BTreeMap::new();
        for node in snapshot.nodes() {
            let id = node.id();
            let sibling_ids = children.get(&id).map(Vec::as_slice).unwrap_or_default();
            let content = RichContent::of(node.content());
            let name = node
                .semantics()
                .map(|semantics| semantics.name())
                .unwrap_or_default();
            let unchanged = self.entries.get(&id).is_some_and(|entry| {
                entry.parent == node.parent()
                    && entry.viewport == viewport
                    && entry.children == sibling_ids
                    && entry.content == content
                    && entry.text == node.style().text
                    && entry.name == name
                    && entry.generation == self.generation
                    && entry.layout == *node.layout()
            });
            let entry = match self.entries.remove(&id) {
                Some(entry) if unchanged => entry,
                _ => Entry {
                    layout: node.layout().clone(),
                    parent: node.parent(),
                    children: sibling_ids.to_vec(),
                    viewport,
                    content,
                    name: name.to_owned(),
                    text: node.style().text,
                    generation: self.generation,
                },
            };
            entries.insert(id, entry);
        }
        self.entries = entries;
    }
}

impl Default for LayoutCache {
    fn default() -> Self {
        Self::new()
    }
}

/// Returns the accessible name, which fallback text measurement reads.
fn name_of(node: &NodeSnapshot) -> String {
    node.semantics()
        .map(|semantics| semantics.name().to_owned())
        .unwrap_or_default()
}

fn children_of(nodes: &[NodeSnapshot]) -> BTreeMap<NodeId, Vec<NodeId>> {
    let mut children: BTreeMap<NodeId, Vec<NodeId>> = BTreeMap::new();
    for node in nodes {
        children.entry(node.id()).or_default();
        if let Some(parent) = node.parent() {
            children.entry(parent).or_default().push(node.id());
        }
    }
    children
}
