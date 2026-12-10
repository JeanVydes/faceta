//! Explicit runtime lifecycle and typed failures.

use std::time::Duration;

use crate::identity::{NodeId, SemanticPath};

use super::CommandId;

/// The current execution phase of the single-writer runtime.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Status {
    /// Ready to admit and dispatch another command.
    Ready,
    /// Running application code for exactly one command.
    Applying(CommandId),
    /// Admission is closed while queued commands receive cancellations.
    Stopping,
    /// Shutdown is complete.
    Stopped,
    /// The runtime can serve its last snapshot and cancel pending work.
    Faulted(Fault),
}

/// An error that prevents the runtime from publishing another coherent revision.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Fault {
    /// A view declared more than one control with the same canonical path.
    #[error("duplicate semantic path {0}")]
    DuplicatePath(SemanticPath),
    /// The projection references a parent absent from its prepared ancestry.
    #[error("retained view has no parent at {0}")]
    InvalidParent(SemanticPath),
    /// An internal path mapping referred to a slot that could no longer be used.
    #[error("retained control slot is inconsistent for handle {0:?}")]
    InvalidSlot(NodeId),
    /// A sibling scope could not resolve a stable sibling order.
    #[error("retained sibling order is inconsistent at {0}")]
    InvalidOrder(SemanticPath),
    /// A reusable slot could not be reclaimed.
    #[error("retained arena free index did not identify a vacant slot")]
    InvalidFreeSlot,
    /// The runtime cannot assign a larger logical revision.
    #[error("logical revision exhausted")]
    RevisionExhausted,
    /// A memoized view was observed changing what it depends on.
    #[error("memo {0} changed its dependencies while it was being evaluated")]
    UnstableMemo(String),
}

/// A runtime could not initialize its first snapshot.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum StartError {
    /// No additional process-local runtime identity is available.
    #[error("runtime identity exhausted")]
    IdentityExhausted,
    /// The initial view cannot be mounted.
    #[error("initial view cannot be mounted")]
    InitialView(#[from] Fault),
}

/// A host could not dispatch a logical turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum DriveError {
    /// A second turn was attempted before the current command completed.
    #[error("command {0:?} is already applying")]
    Reentrant(CommandId),
    /// The host supplied an earlier monotonic time.
    #[error("host time {supplied:?} precedes runtime time {previous:?}")]
    ClockReversed {
        /// Last time observed by the runtime.
        previous: Duration,
        /// Time supplied for the current turn.
        supplied: Duration,
    },
}

/// Why a queued command was cancelled without calling the application.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum CancelReason {
    /// The host requested shutdown.
    Shutdown,
    /// A previous turn faulted.
    RuntimeFault,
}
