//! Stable semantic selectors and generational identities for retained controls.

mod arena;
mod path;

use std::sync::atomic::{AtomicU64, Ordering};

pub(crate) use arena::Arena;
pub use path::{NodeKey, PathError, SemanticPath};

/// An opaque handle to one retained control in one runtime.
///
/// Replacing or removing a control retires the handle, even if the runtime
/// reuses its slot or mounts another control at the same semantic path.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId {
    runtime: RuntimeId,
    slot: usize,
    generation: u64,
}

impl NodeId {
    /// Builds a handle from its parts.
    ///
    /// This is public only for tests and host adapters that reconstruct a
    /// handle they already observed. A hand-built handle still fails every
    /// arena check unless it matches a live slot and generation.
    pub const fn for_test(runtime: RuntimeId, slot: usize, generation: u64) -> Self {
        Self {
            runtime,
            slot,
            generation,
        }
    }
}

/// The process-local identity of a running application.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RuntimeId(u64);

impl RuntimeId {
    /// Returns the process-local numeric identity.
    pub const fn get(self) -> u64 {
        self.0
    }

    /// Builds an identity from its parts, for tests and adapters that already
    /// observed one.
    pub const fn for_test(value: u64) -> Self {
        Self(value)
    }
}

static NEXT_RUNTIME: AtomicU64 = AtomicU64::new(1);

pub(crate) fn next_runtime() -> Option<RuntimeId> {
    let mut current = NEXT_RUNTIME.load(Ordering::Relaxed);
    loop {
        let following = current.checked_add(1)?;
        match NEXT_RUNTIME.compare_exchange_weak(
            current,
            following,
            Ordering::Relaxed,
            Ordering::Relaxed,
        ) {
            Ok(allocated) => return Some(RuntimeId(allocated)),
            Err(observed) => current = observed,
        }
    }
}
