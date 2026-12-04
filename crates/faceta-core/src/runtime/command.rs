//! Typed inputs and receipts in the application command queue.

use crate::identity::{NodeId, RuntimeId};
use crate::view::{Action, ActionError};

use super::{CancelReason, Fault, Revision, Status};

/// An admission sequence scoped to one runtime.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CommandId {
    pub(super) runtime: RuntimeId,
    pub(super) sequence: u64,
}

impl CommandId {
    /// Identifies the runtime that admitted the command.
    pub fn runtime_id(self) -> RuntimeId {
        self.runtime
    }

    /// Returns the monotonic admission sequence within its runtime.
    pub fn sequence(self) -> u64 {
        self.sequence
    }
}

/// Work admitted to the runtime's single FIFO queue.
#[derive(Clone, Debug)]
pub enum Command<M, E = ()> {
    /// Dispatch a semantic interaction to a retained control.
    Action(ActionRequest),
    /// Deliver a typed application message.
    Message(M),
    /// Deliver the terminal result of a managed effect.
    Effect {
        /// Operation that finished.
        operation: super::OperationId,
        /// Terminal result reported by the host.
        completion: super::Completion<E>,
    },
}

/// A semantic action targeted at a particular instance of a control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionRequest {
    pub(super) target: NodeId,
    pub(super) action: Action,
    pub(super) expected: Option<Revision>,
}

impl ActionRequest {
    /// Constructs a request against the target's state at dispatch time.
    pub fn new(target: NodeId, action: Action) -> Self {
        Self {
            target,
            action,
            expected: None,
        }
    }

    /// Requires the runtime to still be at the observed control-tree revision.
    pub fn at_revision(mut self, expected: Revision) -> Self {
        self.expected = Some(expected);
        self
    }
}

/// A request could not enter the bounded queue.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum SubmitError {
    /// The runtime has reached its configured capacity.
    #[error("command queue is full")]
    Full,
    /// The runtime has stopped admitting commands.
    #[error("runtime does not accept commands in state {0:?}")]
    Closed(Status),
    /// No additional admission sequence can be assigned.
    #[error("command sequence exhausted")]
    SequenceExhausted,
}

/// An admitted action failed its preconditions at dispatch time.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Rejection {
    /// The handle was removed or belongs to another runtime.
    #[error("target is stale or belongs to a different runtime")]
    StaleTarget,
    /// The observed revision no longer matches the committed tree.
    #[error("expected revision {expected:?} but found {actual:?}")]
    RevisionConflict {
        /// Revision required by the request.
        expected: Revision,
        /// Current committed revision.
        actual: Revision,
    },
    /// The target is live but cannot perform the action.
    #[error(transparent)]
    Action(#[from] ActionError),
}

/// The terminal result of one admitted command.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Outcome {
    /// The command was applied and changed the observable control tree.
    Applied,
    /// The command was applied and the observable control tree stayed equal.
    NoChange,
    /// An action failed validation before application code ran.
    Rejected(Rejection),
    /// The runtime closed before the command could run.
    Cancelled(CancelReason),
    /// Projection failed after application code ran.
    Faulted(Fault),
}

/// Dispatch outcome paired with the latest coherent revision after the turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Receipt {
    /// Sequence originally assigned by admission.
    pub command: CommandId,
    /// Revision of the published control tree.
    pub revision: Revision,
    /// Result of dispatch.
    pub outcome: Outcome,
}
