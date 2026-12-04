//! Managed effects: planned work that runs after a commit.
//!
//! An effect is issued only after the turn that planned it has committed. Its
//! completion comes back as a later command carrying the operation identity,
//! so a result that outlives its owner is rejected instead of applied to a
//! replacement.

use crate::identity::{NodeId, RuntimeId};

/// Identifies one issued effect within a runtime.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OperationId {
    pub(super) runtime: RuntimeId,
    pub(super) sequence: u64,
}

impl OperationId {
    /// Builds an operation identity for tests and adapters that already
    /// observed one. A hand-built identity never matches a live operation
    /// unless both parts agree.
    pub const fn for_test(runtime: RuntimeId, sequence: u64) -> Self {
        Self { runtime, sequence }
    }

    /// Identifies the runtime that issued the operation.
    pub fn runtime_id(self) -> RuntimeId {
        self.runtime
    }

    /// Returns the monotonic issue sequence within its runtime.
    pub fn sequence(self) -> u64 {
        self.sequence
    }
}

/// How long an effect remains valid.
///
/// A stale completion is a completion whose owner is gone or whose scope was
/// replaced. The runtime discards those instead of delivering them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Lifetime {
    /// Valid until the runtime shuts down.
    Application,
    /// Valid while the node generation that planned it is mounted.
    Node(NodeId),
}

/// The terminal result of one effect.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Completion<T> {
    /// The host produced a value.
    Finished(T),
    /// The host could not perform the effect.
    Failed(String),
    /// The owner went away or shutdown cancelled the operation.
    Cancelled,
}

/// A planned effect with its identity and lifetime.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Effect<E> {
    /// Operation identity assigned at issue time.
    pub operation: OperationId,
    /// How long the operation may still complete.
    pub lifetime: Lifetime,
    /// Host-defined request, such as a clipboard read.
    pub request: E,
}

/// A planned effect before it has been issued.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pending<E> {
    pub(crate) lifetime: Lifetime,
    pub(crate) request: E,
}

impl<E> Pending<E> {
    /// Plans an effect tied to the application's lifetime.
    pub fn application(request: E) -> Self {
        Self {
            lifetime: Lifetime::Application,
            request,
        }
    }

    /// Plans an effect tied to one retained node generation.
    pub fn node(owner: NodeId, request: E) -> Self {
        Self {
            lifetime: Lifetime::Node(owner),
            request,
        }
    }

    /// Returns the planned lifetime.
    pub fn lifetime(&self) -> Lifetime {
        self.lifetime
    }
}
