//! Versioned presentation patches.
//!
//! A patch describes the difference between two published projections. It
//! names the revision it must be applied to and the revision it produces, so
//! a presenter that skipped one detects the gap instead of mixing revisions.

use crate::identity::NodeId;
use crate::view::NodeSnapshot;

use super::Revision;

/// One structural or property change in a projection.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Change {
    /// A new retained node appears at `index` among its siblings.
    Insert {
        /// Position among siblings.
        index: usize,
        /// Newly mounted node.
        node: NodeSnapshot,
    },
    /// A retained node disappears.
    Remove {
        /// Handle that is retired.
        id: NodeId,
    },
    /// A retained node changes position among its siblings.
    Move {
        /// Handle that moved.
        id: NodeId,
        /// New position among siblings.
        index: usize,
    },
    /// A retained node keeps its handle but changes properties.
    Update {
        /// Updated observation.
        node: NodeSnapshot,
    },
}

/// The changes from one revision to the next.
#[derive(Clone, Debug, PartialEq)]
pub struct Patch {
    base: Revision,
    revision: Revision,
    changes: Vec<Change>,
}

impl Patch {
    /// Creates a patch that transforms `base` into `revision`.
    pub fn new(base: Revision, revision: Revision, changes: Vec<Change>) -> Self {
        Self {
            base,
            revision,
            changes,
        }
    }

    /// Returns the revision this patch must be applied to.
    pub fn base(&self) -> Revision {
        self.base
    }

    /// Returns the revision produced by applying this patch.
    pub fn revision(&self) -> Revision {
        self.revision
    }

    /// Returns the changes in application order.
    pub fn changes(&self) -> &[Change] {
        &self.changes
    }

    /// Reports whether the patch changes nothing.
    pub fn is_empty(&self) -> bool {
        self.changes.is_empty()
    }
}

/// Computes the changes that turn `previous` into `next`.
///
/// Nodes are compared by identity, so a reorder produces moves instead of a
/// remove and an insert. The output is deterministic for equal inputs.
pub fn diff(previous: &[NodeSnapshot], next: &[NodeSnapshot]) -> Vec<Change> {
    let previous_ids: std::collections::BTreeMap<_, _> =
        previous.iter().map(|node| (node.id(), node)).collect();
    let next_ids: std::collections::BTreeMap<_, _> =
        next.iter().map(|node| (node.id(), node)).collect();

    let mut changes = Vec::new();
    for (index, node) in next.iter().enumerate() {
        match previous_ids.get(&node.id()) {
            None => changes.push(Change::Insert {
                index,
                node: node.clone(),
            }),
            Some(old) => {
                if !node.same_content(old) {
                    changes.push(Change::Update { node: node.clone() });
                }
                if sibling_index(previous, old.id()) != Some(index) {
                    changes.push(Change::Move {
                        id: node.id(),
                        index,
                    });
                }
            }
        }
    }
    for node in previous {
        if !next_ids.contains_key(&node.id()) {
            changes.push(Change::Remove { id: node.id() });
        }
    }
    changes
}

fn sibling_index(nodes: &[NodeSnapshot], id: NodeId) -> Option<usize> {
    nodes.iter().position(|node| node.id() == id)
}

/// A patch could not be applied.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum PatchError {
    /// The consumer is not at the patch's base revision.
    #[error("patch needs base {expected:?} but the projection is at {actual:?}")]
    WrongBase {
        /// Base the patch requires.
        expected: Revision,
        /// Revision the consumer holds.
        actual: Revision,
    },
    /// The patch itself is inconsistent.
    #[error("patch change {index} refers to a node that is not present")]
    InvalidChange {
        /// Zero-based change index.
        index: usize,
    },
}

/// A projection that applies patches in order.
#[derive(Clone, Debug)]
pub struct Patched {
    revision: Revision,
    nodes: Vec<NodeSnapshot>,
}

impl Patched {
    /// Starts from a coherent snapshot.
    pub fn new(revision: Revision, nodes: Vec<NodeSnapshot>) -> Self {
        Self { revision, nodes }
    }

    /// Returns the currently applied revision.
    pub fn revision(&self) -> Revision {
        self.revision
    }

    /// Returns the current projection.
    pub fn nodes(&self) -> &[NodeSnapshot] {
        &self.nodes
    }

    /// Applies a patch whose base matches the current revision.
    ///
    /// # Errors
    ///
    /// Returns [`PatchError::WrongBase`] on a gap and keeps the current
    /// projection unchanged, so no revision is ever mixed.
    pub fn apply(&mut self, patch: &Patch) -> Result<(), PatchError> {
        if patch.base != self.revision {
            return Err(PatchError::WrongBase {
                expected: patch.base,
                actual: self.revision,
            });
        }
        let mut next = self.nodes.clone();
        for (index, change) in patch.changes.iter().enumerate() {
            match change {
                Change::Insert { index: at, node } => {
                    let at = (*at).min(next.len());
                    next.insert(at, node.clone());
                }
                Change::Remove { id } => {
                    let at = next
                        .iter()
                        .position(|node| node.id() == *id)
                        .ok_or(PatchError::InvalidChange { index })?;
                    next.remove(at);
                }
                Change::Move { id, index: to } => {
                    let from = next
                        .iter()
                        .position(|node| node.id() == *id)
                        .ok_or(PatchError::InvalidChange { index })?;
                    let node = next.remove(from);
                    let to = (*to).min(next.len());
                    next.insert(to, node);
                }
                Change::Update { node } => {
                    let entry = next
                        .iter_mut()
                        .find(|current| current.id() == node.id())
                        .ok_or(PatchError::InvalidChange { index })?;
                    *entry = node.clone();
                }
            }
        }
        self.nodes = next;
        self.revision = patch.revision;
        Ok(())
    }
}
