//! Immutable semantic snapshots and bounded causal trace events.

use std::sync::Arc;

use crate::identity::{RuntimeId, SemanticPath};
use crate::view::NodeSnapshot;

use super::{CommandId, Receipt, ViewWork};

/// The revision of a runtime's published control projection.
///
/// Revisions are scoped to a runtime. An applied command can keep the same
/// revision when it only changes private application state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Revision {
    pub(super) runtime: RuntimeId,
    pub(super) sequence: u64,
}

impl Revision {
    /// Builds a revision for tests and adapters that already know its parts.
    ///
    /// A hand-built revision still compares unequal to any other revision
    /// unless both the runtime and the sequence match.
    pub const fn for_test(runtime: RuntimeId, sequence: u64) -> Self {
        Self { runtime, sequence }
    }

    /// Identifies the runtime that published the revision.
    pub fn runtime_id(self) -> RuntimeId {
        self.runtime
    }

    /// Returns the position in that runtime's publication sequence.
    pub fn sequence(self) -> u64 {
        self.sequence
    }
}

/// A coherent, presentation-independent read of the retained controls.
#[derive(Debug, PartialEq)]
pub struct Snapshot {
    pub(super) revision: Revision,
    pub(super) nodes: Vec<NodeSnapshot>,
}

impl Snapshot {
    /// Identifies the runtime that produced this snapshot.
    pub fn runtime_id(&self) -> RuntimeId {
        self.revision.runtime_id()
    }

    /// Returns the published revision.
    pub fn revision(&self) -> Revision {
        self.revision
    }

    /// Lists nodes in parent-before-child declaration order.
    pub fn nodes(&self) -> &[NodeSnapshot] {
        &self.nodes
    }

    /// Iterates over the direct children of a node or over roots.
    pub fn children(
        &self,
        parent: Option<crate::identity::NodeId>,
    ) -> impl Iterator<Item = &NodeSnapshot> {
        self.nodes
            .iter()
            .filter(move |node| node.parent() == parent)
    }

    /// Finds a node by its canonical path within this snapshot.
    pub fn find(&self, path: &SemanticPath) -> Option<&NodeSnapshot> {
        self.nodes.iter().find(|node| node.path() == path)
    }
}

/// A published revision and the predecessor a consumer must have applied.
///
/// This early runtime publishes a full immutable snapshot with each commit.
#[derive(Clone, Debug)]
pub struct Commit {
    pub(super) base: Revision,
    pub(super) snapshot: Arc<Snapshot>,
    pub(super) patch: super::Patch,
}

impl Commit {
    /// Returns the revision from which the update proceeds.
    pub fn base(&self) -> Revision {
        self.base
    }

    /// Returns a shared reference to the coherent updated projection.
    pub fn snapshot(&self) -> &Arc<Snapshot> {
        &self.snapshot
    }

    /// Returns the incremental changes from `base` to this revision.
    pub fn patch(&self) -> &super::Patch {
        &self.patch
    }
}

/// What ran during one non-idle turn.
#[derive(Clone, Debug)]
pub struct Step {
    /// Result for the dequeued command.
    pub receipt: Receipt,
    /// A new projection, present only when observable state changed.
    pub commit: Option<Commit>,
}

/// A public causal event without action payloads or control values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TraceEvent {
    /// A sequence was admitted to the queue.
    Admitted(CommandId),
    /// A command was selected for dispatch.
    Dispatched(CommandId),
    /// A command published a new immutable revision.
    Published {
        /// Command that caused the change.
        command: CommandId,
        /// Previous projection revision.
        base: Revision,
        /// Published projection revision.
        revision: Revision,
    },
    /// A node was invalidated because its inputs changed.
    Invalidated {
        /// Command whose application caused the change.
        command: CommandId,
        /// Retained node whose projection changed.
        node: crate::identity::NodeId,
        /// Phases that need work.
        phases: crate::view::Dirty,
    },
    /// A view was evaluated with dependency tracking.
    ///
    /// Recorded once per dispatched command, before the projection is
    /// reconciled, so the counts describe the work of that turn's view even
    /// when the turn publishes nothing.
    Evaluated {
        /// Command whose turn evaluated the view.
        command: CommandId,
        /// Bodies executed, memos reused, projections watched and roots produced.
        work: ViewWork,
    },
    /// A command reached its terminal outcome.
    Resolved {
        /// Command that resolved.
        command: CommandId,
        /// Last coherent revision.
        revision: Revision,
    },
}
