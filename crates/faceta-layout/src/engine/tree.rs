//! A solver tree retained across layout passes.
//!
//! Taffy keeps a per-node cache of its last layout and propagates a dirty mark
//! from a changed node to its ancestors. Retaining the tree therefore lets an
//! unchanged subtree answer from that cache, but only while every input the
//! solver read is unchanged. This type owns the tree and makes those inputs
//! explicit:
//!
//! - a node's [`LayoutStyle`](crate::LayoutStyle),
//! - the identity and order of its children,
//! - the viewport, which is the root's size,
//! - the result of intrinsic measurement, via [`LayoutTree::mark_measured`].
//!
//! Anything else that changes what a leaf measures (text, font, resource
//! generation) is invisible here: the caller must report it with
//! `mark_measured` or `invalidate`. A missed invalidation can therefore return
//! a stale box, which is why [`solve`](super::solve) stays the reference path
//! and the tests compare this tree against it.
//!
//! Recovery is to drop the tree: a fresh `LayoutTree::new` followed by the same
//! `sync` and `solve` produces reference results.

mod sync;

use std::{collections::HashMap, hash::Hash};

use taffy::prelude::{AvailableSpace, NodeId, TaffyTree};

use super::{LayoutError, available_space, style};
use crate::{Bounds, LayoutResult, LayoutStyle, Length, Measure, Size};

#[derive(Clone)]
pub(super) struct Entry<K> {
    pub(super) id: K,
    pub(super) parent: Option<K>,
    pub(super) solver: NodeId,
    pub(super) depth: usize,
    /// The portable style the solver holds for this node.
    pub(super) style: LayoutStyle,
}

/// What a [`LayoutTree::sync`] changed in the retained tree.
///
/// The counters describe structural work only. They say nothing about what the
/// solver later recomputes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Synced {
    /// Nodes mounted for the first time.
    pub inserted: usize,
    /// Nodes that left the projection.
    pub removed: usize,
    /// Nodes whose parent or sibling order changed.
    pub updated: usize,
    /// Nodes whose inputs were already current.
    pub unchanged: usize,
}

/// What one solve actually did.
///
/// `computed` and `reused` come from Taffy's dirty marks read before the solve;
/// `measured` counts the intrinsic measurement calls the solver made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SolveWork {
    /// Nodes the solver had to lay out again.
    pub computed: usize,
    /// Nodes whose cached layout the solver kept.
    pub reused: usize,
    /// Leaf measurements the solve performed.
    pub measured: usize,
    /// Whether the solver executed at all.
    pub solver_ran: bool,
}

/// A layout solver retaining its tree between solves.
///
/// The tree is generic over the node identity `K` stored as solver context, so
/// measurement maps a solver node back to the caller's identity.
pub struct LayoutTree<K> {
    pub(super) tree: TaffyTree<K>,
    pub(super) root: Option<NodeId>,
    pub(super) entries: Vec<Entry<K>>,
    pub(super) index: HashMap<K, usize>,
    pub(super) viewport: Option<Size<Length>>,
    /// The boxes of the last solve, kept for a solve the solver skipped.
    last: Option<LayoutResult<K>>,
}

impl<K: Copy + Eq + Hash> Default for LayoutTree<K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Copy + Eq + Hash> LayoutTree<K> {
    /// Creates an empty tree.
    ///
    /// The solver root is mounted by the first [`LayoutTree::sync`], so this
    /// cannot fail.
    pub fn new() -> Self {
        let mut tree = TaffyTree::new();
        tree.disable_rounding();
        Self {
            tree,
            root: None,
            entries: Vec::new(),
            index: HashMap::new(),
            viewport: None,
            last: None,
        }
    }

    /// Solves the retained tree at a viewport.
    ///
    /// The viewport is written into the root's style, so a resize dirties only
    /// the root and what depends on it. Measurement runs only for leaves the
    /// solver decides to lay out again.
    ///
    /// # Errors
    ///
    /// Rejects solver failures, invalid output geometry and measurement
    /// errors.
    pub fn solve<E>(
        &mut self,
        viewport: Size<Length>,
        mut measure: impl FnMut(K, Measure) -> Result<Size<Length>, E>,
    ) -> Result<(LayoutResult<K>, SolveWork), LayoutError<E>>
    where
        E: std::error::Error,
    {
        self.set_viewport(viewport)
            .map_err(LayoutError::from_infallible)?;

        let root = self.root.ok_or(LayoutError::MissingParent)?;
        let solver_ran = self.tree.dirty(root)?;
        let computed = if solver_ran {
            self.entries
                .iter()
                .filter(|entry| self.tree.dirty(entry.solver).unwrap_or(true))
                .count()
        } else {
            0
        };

        let mut measured = 0_usize;
        let mut failure = None;
        let space = taffy::Size {
            width: AvailableSpace::Definite(viewport.width.get()),
            height: AvailableSpace::Definite(viewport.height.get()),
        };
        let root = self.root.ok_or(LayoutError::MissingParent)?;
        self.tree
            .compute_layout_with_measure(root, space, |input, _, node, style| {
                taffy::compute_leaf_layout(
                    input,
                    style,
                    |_, _| 0.0,
                    |known, available| {
                        let Some(node) = node.as_deref() else {
                            return taffy::Size::ZERO;
                        };
                        if failure.is_some() {
                            return taffy::Size::ZERO;
                        }
                        measured = measured.saturating_add(1);
                        let constraints = Measure {
                            known: Size::new(known.width, known.height),
                            available: Size::new(
                                available_space(available.width),
                                available_space(available.height),
                            ),
                        };
                        match measure(*node, constraints) {
                            Ok(size) => taffy::Size {
                                width: size.width.get(),
                                height: size.height.get(),
                            },
                            Err(error) => {
                                failure = Some(error);
                                taffy::Size::ZERO
                            }
                        }
                    },
                )
            })?;
        if let Some(error) = failure {
            return Err(LayoutError::Measurement(error));
        }

        let work = SolveWork {
            computed,
            reused: self.entries.len().saturating_sub(computed),
            measured,
            solver_ran,
        };
        // A solve the solver skipped cannot change a box: the tree was clean,
        // so every retained layout is exactly what produced the last result.
        if !solver_ran && let Some(last) = &self.last {
            return Ok((last.clone(), work));
        }
        let result = self.geometry()?;
        self.last = Some(result.clone());
        Ok((result, work))
    }

    /// Reports that an intrinsic input of a node changed.
    ///
    /// Call this when text, font or a measured resource changed for `key`.
    /// Unknown keys are ignored, because they are not in the retained tree.
    ///
    /// # Errors
    ///
    /// Returns a solver error if the mark cannot be written.
    pub fn mark_measured(&mut self, key: K) -> Result<(), LayoutError<std::convert::Infallible>> {
        self.mark(key)
    }

    /// Discards the retained layout of a node and of its ancestors.
    ///
    /// The next solve recomputes the node, its ancestors and anything that
    /// depended on them. Unknown keys are ignored.
    ///
    /// # Errors
    ///
    /// Returns a solver error if the node cannot be marked.
    pub fn invalidate(&mut self, key: K) -> Result<(), LayoutError<std::convert::Infallible>> {
        self.mark(key)
    }

    /// Returns the retained box of a node, if the tree has been solved.
    pub fn bounds(&self, key: K) -> Option<Bounds> {
        let at = *self.index.get(&key)?;
        let entry = self.entries.get(at)?;
        let layout = self.tree.layout(entry.solver).ok()?;
        Some(Bounds {
            x: layout.location.x,
            y: layout.location.y,
            size: Size::new(
                Length::new(layout.size.width).ok()?,
                Length::new(layout.size.height).ok()?,
            ),
        })
    }

    /// Returns how many nodes the tree retains.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Reports whether the tree retains no node.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn mark(&mut self, key: K) -> Result<(), LayoutError<std::convert::Infallible>> {
        let Some(at) = self.index.get(&key).copied() else {
            return Ok(());
        };
        let entry = self.entries.get(at).ok_or(LayoutError::MissingParent)?;
        self.tree.mark_dirty(entry.solver)?;
        Ok(())
    }

    fn set_viewport(
        &mut self,
        viewport: Size<Length>,
    ) -> Result<(), LayoutError<std::convert::Infallible>> {
        if self.viewport == Some(viewport) {
            return Ok(());
        }
        let style = crate::LayoutStyle {
            size: Size::new(
                crate::Dimension::Length(viewport.width),
                crate::Dimension::Length(viewport.height),
            ),
            ..crate::LayoutStyle::default()
        };
        let root = self.root.ok_or(LayoutError::MissingParent)?;
        self.tree.set_style(root, style::convert(&style))?;
        self.viewport = Some(viewport);
        Ok(())
    }

    fn geometry<E>(&self) -> Result<LayoutResult<K>, LayoutError<E>> {
        let mut boxes: HashMap<K, Bounds> = HashMap::with_capacity(self.entries.len());
        for entry in &self.entries {
            let layout = self.tree.layout(entry.solver)?;
            let (parent_x, parent_y) = match entry.parent {
                Some(parent) => {
                    let bounds = boxes.get(&parent).ok_or(LayoutError::MissingParent)?;
                    (bounds.x, bounds.y)
                }
                None => (0.0, 0.0),
            };
            let x = parent_x + layout.location.x;
            let y = parent_y + layout.location.y;
            if !x.is_finite() || !y.is_finite() {
                return Err(LayoutError::InvalidOrigin);
            }
            let size = Size::new(
                Length::new(layout.size.width)?,
                Length::new(layout.size.height)?,
            );
            boxes.insert(entry.id, Bounds { x, y, size });
        }
        Ok(LayoutResult::from_boxes(boxes))
    }
}
