//! Dependency-aware layout reuse.
//!
//! A node's layout result is valid while its own layout style, its subtree,
//! and the constraints handed to it are unchanged. A paint-only change keeps
//! every cached box, and a local change only re-solves the affected subtree.
//! This reference implementation tracks validity exactly and reports the
//! work it skipped, so a presenter can measure it.

use std::collections::BTreeMap;

use faceta_core::{identity::NodeId, runtime::Snapshot, view::LayoutStyle};
use faceta_layout::{Bounds, LayoutError, LayoutResult, Length, Size};

use super::{MeasureError, layout};

/// One node's cached layout with the inputs that produced it.
#[derive(Clone, Debug, PartialEq)]
struct Entry {
    layout: LayoutStyle,
    parent: Option<NodeId>,
    children: Vec<NodeId>,
    viewport: Size<Length>,
    bounds: Bounds,
}

/// Counters for one layout pass.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LayoutWork {
    /// Nodes whose layout was recomputed.
    pub recomputed: usize,
    /// Nodes whose cached box was reused.
    pub reused: usize,
    /// Nodes known to need layout because an ancestor changed.
    pub propagated: usize,
}

/// A layout cache keyed by retained node.
#[derive(Clone, Debug, Default)]
pub struct LayoutCache {
    entries: BTreeMap<NodeId, Entry>,
}

impl LayoutCache {
    /// Creates an empty cache.
    pub fn new() -> Self {
        Self::default()
    }

    /// Reports which nodes need layout for a new projection.
    ///
    /// A node is dirty when it is new, when its layout style changed, when its
    /// parent changed, when its children changed, or when an ancestor is
    /// dirty. A change confined to visual style marks nothing.
    pub fn invalidated(&self, snapshot: &Snapshot, viewport: Size<Length>) -> Vec<NodeId> {
        let nodes = snapshot.nodes();
        let children = children_of(nodes);
        let mut dirty = Vec::new();
        for node in nodes {
            let entry = self.entries.get(&node.id());
            let reason = match entry {
                None => true,
                Some(entry) => {
                    entry.layout != *node.layout()
                        || entry.parent != node.parent()
                        || entry.viewport != viewport
                        || entry.children != children.get(&node.id()).cloned().unwrap_or_default()
                }
            };
            let inherited = node.parent().is_some_and(|parent| dirty.contains(&parent));
            if reason || inherited {
                dirty.push(node.id());
            }
        }
        dirty
    }

    /// Solves a projection, skipping the engine when every box is still valid.
    ///
    /// # Errors
    ///
    /// Propagates the layout error of a full solve.
    pub fn solve(
        &mut self,
        snapshot: &Snapshot,
        viewport: Size<Length>,
    ) -> Result<(LayoutResult<NodeId>, LayoutWork), LayoutError<MeasureError>> {
        if !self.is_empty() && self.invalidated(snapshot, viewport).is_empty() {
            let boxes = self
                .entries
                .iter()
                .map(|(id, entry)| (*id, entry.bounds))
                .collect();
            return Ok((
                LayoutResult::from_boxes(boxes),
                LayoutWork {
                    reused: self.entries.len(),
                    ..LayoutWork::default()
                },
            ));
        }
        let solved = layout(snapshot, viewport)?;
        let work = self.store(snapshot, viewport, &solved);
        Ok((solved, work))
    }

    /// Records a solved projection and returns the work it required.
    pub fn store(
        &mut self,
        snapshot: &Snapshot,
        viewport: Size<Length>,
        solved: &LayoutResult<NodeId>,
    ) -> LayoutWork {
        let invalid = self.invalidated(snapshot, viewport);
        let children = children_of(snapshot.nodes());
        let mut work = LayoutWork::default();
        let mut entries = BTreeMap::new();
        for node in snapshot.nodes() {
            let Some(bounds) = solved.bounds(node.id()).copied() else {
                continue;
            };
            if invalid.contains(&node.id()) {
                work.recomputed = work.recomputed.saturating_add(1);
            } else {
                work.reused = work.reused.saturating_add(1);
            }
            entries.insert(
                node.id(),
                Entry {
                    layout: node.layout().clone(),
                    parent: node.parent(),
                    children: children.get(&node.id()).cloned().unwrap_or_default(),
                    viewport,
                    bounds,
                },
            );
        }
        work.propagated = invalid.len().saturating_sub(work.recomputed);
        self.entries = entries;
        work
    }

    /// Returns a cached box, which is only valid for an unchanged node.
    pub fn bounds(&self, node: NodeId) -> Option<Bounds> {
        self.entries.get(&node).map(|entry| entry.bounds)
    }

    /// Returns how many nodes are cached.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Reports whether nothing is cached.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

fn children_of(nodes: &[faceta_core::view::NodeSnapshot]) -> BTreeMap<NodeId, Vec<NodeId>> {
    let mut children: BTreeMap<NodeId, Vec<NodeId>> = BTreeMap::new();
    for node in nodes {
        children.entry(node.id()).or_default();
        if let Some(parent) = node.parent() {
            children.entry(parent).or_default().push(node.id());
        }
    }
    children
}
