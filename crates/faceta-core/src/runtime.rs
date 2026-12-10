//! Command admission, committed observations, and the application update loop.

mod application;
mod command;
mod effect;
mod evaluation;
mod lifecycle;
mod observation;
mod patch;
mod queue;
mod registry;
mod runner;

pub use application::{Application, Update};
pub use command::{
    ActionRequest, Command, CommandId, Outcome, Payload, Receipt, Rejection, SubmitError,
};
pub use effect::{Completion, Effect, Lifetime, OperationId, Pending};
pub use evaluation::{
    DependencyKey, Fingerprint, Fingerprinted, Fnv, Hashed, MemoStore, ViewContext, ViewWork,
    fingerprint,
};
pub use lifecycle::{CancelReason, DriveError, Fault, StartError, Status};
pub use observation::{Commit, Revision, Snapshot, Step, TraceEvent};
pub use patch::{Change, Patch, PatchError, Patched, diff};
pub use registry::Reconciled;
pub use runner::{Limits, Runtime};
