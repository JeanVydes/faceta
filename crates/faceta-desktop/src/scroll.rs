//! Scroll bars and momentum driven by the host clock.
//!
//! A scroll container holds an offset with bounds, a viewport, and a
//! velocity. Fling decays that velocity deterministically, so the same input
//! and time deltas always produce the same offsets.

use faceta_core::view::{Scroll, ScrollCommand};

/// A scrollable container with momentum.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollBar {
    scroll: Scroll,
    viewport: f32,
    content: f32,
    velocity: f32,
    friction: f32,
    thumb_min: f32,
}

impl ScrollBar {
    /// Creates a container for content of the given extents.
    pub fn new(content: f32, viewport: f32) -> Self {
        Self {
            scroll: Scroll::new(content, viewport),
            viewport,
            content,
            velocity: 0.0,
            friction: 0.92,
            thumb_min: 8.0,
        }
    }

    /// Sets the per-step velocity decay in `0.0..1.0`.
    ///
    /// A value of zero stops immediately, which is what reduced motion uses.
    pub fn with_friction(mut self, friction: f32) -> Self {
        self.friction = friction.clamp(0.0, 1.0);
        self
    }

    /// Returns the current offset.
    pub fn offset(&self) -> f32 {
        self.scroll.offset()
    }

    /// Returns the remaining velocity.
    pub fn velocity(&self) -> f32 {
        self.velocity
    }

    /// Updates the content extent, clamping the offset.
    pub fn set_content(&mut self, content: f32) {
        self.content = content;
        self.scroll = Scroll::new(content, self.viewport);
        let _ = self
            .scroll
            .apply(ScrollCommand::To(self.offset()), self.viewport);
    }

    /// Applies a scroll command immediately and stops any fling.
    pub fn apply(&mut self, command: ScrollCommand) -> f32 {
        self.velocity = 0.0;
        self.scroll.apply(command, self.viewport)
    }

    /// Starts a fling with an initial velocity in units per step.
    pub fn fling(&mut self, velocity: f32) {
        self.velocity = velocity;
    }

    /// Advances momentum by one time step, returning the new offset.
    ///
    /// The fling stops at the edges instead of bouncing.
    pub fn advance(&mut self, delta_seconds: f32) -> f32 {
        if self.velocity == 0.0 || delta_seconds <= 0.0 {
            return self.offset();
        }
        let previous = self.offset();
        let next = self.scroll.apply(
            ScrollCommand::By(self.velocity * delta_seconds),
            self.viewport,
        );
        let hit_edge = next != previous + self.velocity * delta_seconds;
        self.velocity *= self.friction.powf(delta_seconds.max(0.001) * 60.0);
        if hit_edge || self.velocity.abs() < 0.5 {
            self.velocity = 0.0;
        }
        next
    }

    /// Reports whether momentum is still moving the view.
    pub fn is_moving(&self) -> bool {
        self.velocity != 0.0
    }

    /// Returns the thumb rectangle as `(start, length)` along the axis.
    ///
    /// The thumb has a minimum length so it stays grabbable in long content.
    pub fn thumb(&self) -> (f32, f32) {
        if self.content <= self.viewport || self.content <= 0.0 {
            return (0.0, self.viewport);
        }
        let ratio = self.viewport / self.content;
        let length = (self.viewport * ratio)
            .max(self.thumb_min)
            .min(self.viewport);
        let travel = self.viewport - length;
        let progress = if self.scroll.max() > 0.0 {
            self.offset() / self.scroll.max()
        } else {
            0.0
        };
        (travel * progress, length)
    }

    /// Maps a pointer position on the track to an offset and applies it.
    pub fn drag_thumb(&mut self, position: f32) -> f32 {
        let (_, length) = self.thumb();
        let travel = self.viewport - length;
        if travel <= 0.0 {
            return self.offset();
        }
        let progress = (position / travel).clamp(0.0, 1.0);
        self.apply(ScrollCommand::To(progress * self.scroll.max()))
    }
}
