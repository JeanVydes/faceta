//! One solved layout per revision, shared by hit testing and painting.
//!
//! A presenter needs the same boxes twice: once to decide which node the
//! pointer is over, and once to draw. Solving each time repeats work, and
//! rebuilding hit areas by scanning the projection repeats it again. This
//! type keeps the last solve and its hit areas keyed by revision and viewport,
//! so an input event and the following frame reuse one result.

use faceta_core::{
    identity::NodeId,
    runtime::{Revision, Snapshot},
};
use faceta_layout::{Bounds, LayoutError, LayoutResult, Length, Size};

use super::{HitArea, LayoutCache, MeasureError, layout};

/// A solved projection with its hit areas.
pub struct FrameLayout {
    revision: Revision,
    viewport: Size<Length>,
    solved: LayoutResult<NodeId>,
    areas: Vec<HitArea>,
}

impl FrameLayout {
    /// Solves a projection at a viewport.
    ///
    /// # Errors
    ///
    /// Propagates the measurement or solver error.
    pub fn solve(
        snapshot: &Snapshot,
        viewport: Size<Length>,
    ) -> Result<Self, LayoutError<MeasureError>> {
        let solved = layout(snapshot, viewport)?;
        let areas = hit_areas(snapshot, &solved);
        Ok(Self {
            revision: snapshot.revision(),
            viewport,
            solved,
            areas,
        })
    }

    /// Returns the solved boxes.
    pub fn result(&self) -> &LayoutResult<NodeId> {
        &self.solved
    }

    /// Returns the interactive areas in paint order.
    pub fn areas(&self) -> &[HitArea] {
        &self.areas
    }

    /// Returns the box of one node.
    pub fn bounds(&self, node: NodeId) -> Option<Bounds> {
        self.solved.bounds(node).copied()
    }

    /// Reports whether this solve still matches a projection and viewport.
    pub fn matches(&self, snapshot: &Snapshot, viewport: Size<Length>) -> bool {
        self.revision == snapshot.revision() && self.viewport == viewport
    }

    /// Returns the topmost interactive node under a point.
    pub fn node_at(&self, x: f32, y: f32) -> Option<NodeId> {
        super::topmost(&self.areas, faceta_core::input::Pointer { x, y })
    }

    /// Returns the semantic role name of the topmost node under a point.
    pub fn role_at(&self, snapshot: &Snapshot, x: f32, y: f32) -> Option<&'static str> {
        let node = self.node_at(x, y)?;
        snapshot
            .nodes()
            .iter()
            .find(|entry| entry.id() == node)?
            .semantics()
            .map(|semantics| semantics.role().name())
    }
}

/// A layout cache that also keeps the last frame.
///
/// This is what a presenter holds: it avoids re-solving an unchanged
/// projection and hands the same boxes to routing and painting.
#[derive(Default)]
pub struct FrameCache {
    cache: LayoutCache,
    frame: Option<FrameLayout>,
}

impl FrameCache {
    /// Creates an empty cache.
    pub fn new() -> Self {
        Self::default()
    }

    /// Solves a projection, reusing the previous solve when nothing changed.
    ///
    /// # Errors
    ///
    /// Propagates the measurement or solver error.
    pub fn solve(
        &mut self,
        snapshot: &Snapshot,
        viewport: Size<Length>,
    ) -> Result<&FrameLayout, LayoutError<MeasureError>> {
        if self
            .frame
            .as_ref()
            .is_none_or(|frame| !frame.matches(snapshot, viewport))
        {
            let (solved, _) = self.cache.solve(snapshot, viewport)?;
            let areas = hit_areas(snapshot, &solved);
            self.frame = Some(FrameLayout {
                revision: snapshot.revision(),
                viewport,
                solved,
                areas,
            });
        }
        // `solve` always fills the frame, so this is only a fallback for the
        // borrow checker's view of the option.
        self.frame.as_ref().ok_or(LayoutError::MissingParent)
    }

    /// Returns the last solved frame, if any.
    pub fn frame(&self) -> Option<&FrameLayout> {
        self.frame.as_ref()
    }

    /// Drops the cached frame so the next solve recomputes it.
    pub fn clear(&mut self) {
        self.frame = None;
    }
}

/// Builds hit areas from the interactive nodes of a projection.
///
/// Only nodes that bound an action can receive pointer input, and a zero-area
/// box cannot contain a point, so both are filtered out here instead of in
/// every presenter.
pub fn hit_areas(snapshot: &Snapshot, solved: &LayoutResult<NodeId>) -> Vec<HitArea> {
    snapshot
        .nodes()
        .iter()
        .filter_map(|node| {
            let bounds = solved.bounds(node.id()).copied()?;
            let interactive = node
                .semantics()
                .is_some_and(|semantics| !semantics.actions().is_empty());
            (interactive && bounds.size.width.get() > 0.0 && bounds.size.height.get() > 0.0)
                .then_some(HitArea::new(node.id(), bounds))
        })
        .collect()
}

/// Wall-clock tracking for a presenter.
///
/// The runtime clock is virtual, so a native host feeds it the elapsed real
/// time. Keeping the last instant here means every presenter advances the
/// same way instead of re-deriving the delta.
#[derive(Debug)]
pub struct Clock {
    last: std::time::Instant,
}

impl Clock {
    /// Starts the clock now.
    pub fn new() -> Self {
        Self {
            last: std::time::Instant::now(),
        }
    }

    /// Returns the time since the previous call and restarts the measurement.
    pub fn split(&mut self) -> std::time::Duration {
        let now = std::time::Instant::now();
        let delta = now.duration_since(self.last);
        self.last = now;
        delta
    }

    /// Converts a deadline expressed on the runtime clock into a wall-clock
    /// instant, anchored at the last split.
    pub fn deadline(
        &self,
        now: std::time::Duration,
        at: std::time::Duration,
    ) -> Option<std::time::Instant> {
        self.last.checked_add(at.checked_sub(now)?)
    }
}

impl Default for Clock {
    fn default() -> Self {
        Self::new()
    }
}

/// Records the interaction state of every node from a router.
///
/// Presenters use this to style hover, press, and focus without each one
/// rebuilding the map.
pub fn interactions(
    snapshot: &Snapshot,
    router: &super::Router,
) -> std::collections::BTreeMap<NodeId, faceta_core::view::Interaction> {
    let hovered = router.hovered();
    let pressed = router.pressed();
    let focused = router.focused();
    snapshot
        .nodes()
        .iter()
        .map(|node| {
            let id = node.id();
            (
                id,
                faceta_core::view::Interaction {
                    hovered: hovered == Some(id),
                    pressed: pressed == Some(id),
                    focused: focused == Some(id),
                },
            )
        })
        .collect()
}
