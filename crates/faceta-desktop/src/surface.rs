//! Window and surface lifecycle for the desktop host.
//!
//! The lifecycle is a state machine independent of winit. A window may exist
//! with no attached surface, and a surface can be lost and recreated without
//! invalidating the logical runtime.

/// The state of one native surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceLifecycle {
    /// A window exists but nothing is attached to it.
    Detached,
    /// The surface is acquired and can be presented to.
    Ready,
    /// The surface was lost and must be recreated.
    Lost,
    /// The window is minimized or occluded; no work should be presented.
    Suspended,
    /// The window is closing and nothing more will be presented.
    Closing,
}

/// A lifecycle event from the platform.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SurfaceEvent {
    /// The window was created.
    Created,
    /// A surface was acquired successfully.
    Acquired,
    /// The surface was lost, for example on device reset.
    Lost,
    /// The window was minimized or fully occluded.
    Suspended,
    /// The window became visible again.
    Resumed,
    /// The window is closing.
    Closing,
}

impl SurfaceLifecycle {
    /// Applies one event, returning the next state.
    ///
    /// An event that does not apply to the current state is a no-op, so a late
    /// or duplicated platform event cannot move the lifecycle backwards.
    pub fn apply(self, event: SurfaceEvent) -> Self {
        use SurfaceEvent as E;
        use SurfaceLifecycle as S;
        match (self, event) {
            (S::Closing, _) => S::Closing,
            (_, E::Closing) => S::Closing,
            (S::Detached | S::Lost | S::Suspended, E::Created) => S::Detached,
            (S::Detached | S::Lost, E::Acquired) => S::Ready,
            (S::Ready, E::Lost) => S::Lost,
            (S::Ready | S::Detached, E::Suspended) => S::Suspended,
            (S::Suspended, E::Resumed) => S::Detached,
            _ => self,
        }
    }

    /// Reports whether the presenter should produce work.
    pub const fn is_active(self) -> bool {
        matches!(self, Self::Ready)
    }
}

/// A surface operation failed.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum SurfaceError {
    /// The window handle is no longer valid.
    #[error("the window is closed")]
    Closed,
    /// The backend could not create a surface for the window.
    #[error("could not acquire a surface: {0}")]
    Acquire(String),
    /// The surface size was zero, which some backends cannot present.
    #[error("the surface has zero extent")]
    ZeroExtent,
}
