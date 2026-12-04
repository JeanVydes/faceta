//! Interpolation and easing for animatable values.
//!
//! Interpolation is pure and deterministic: the same inputs always produce the
//! same output, so animation advances with the host clock instead of real
//! time.

use super::{Color, Length};

/// A value that can be interpolated toward a target.
pub trait Lerp: Copy {
    /// Interpolates from `self` to `target` by `t` in `0.0..=1.0`.
    fn lerp(self, target: Self, t: f32) -> Self;
}

impl Lerp for f32 {
    fn lerp(self, target: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        self + (target - self) * t
    }
}

impl Lerp for Length {
    fn lerp(self, target: Self, t: f32) -> Self {
        Length::new(self.get().lerp(target.get(), t)).unwrap_or(self)
    }
}

impl Lerp for Color {
    fn lerp(self, target: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let channel = |from: u8, to: u8| {
            let value = f32::from(from).lerp(f32::from(to), t).round();
            value.clamp(0.0, 255.0) as u8
        };
        Color::rgba(
            channel(self.red(), target.red()),
            channel(self.green(), target.green()),
            channel(self.blue(), target.blue()),
            channel(self.alpha(), target.alpha()),
        )
    }
}

/// A timing curve mapping linear progress to eased progress.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Easing {
    /// Constant speed.
    #[default]
    Linear,
    /// Slow start and end, faster in the middle.
    EaseInOut,
    /// Slow start.
    EaseOut,
}

impl Easing {
    /// Applies the curve to progress in `0.0..=1.0`.
    pub fn apply(self, progress: f32) -> f32 {
        let t = progress.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::EaseInOut => t * t * (3.0 - 2.0 * t),
            Self::EaseOut => 1.0 - (1.0 - t) * (1.0 - t),
        }
    }
}

/// A value moving toward a target over a fixed duration.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Animated<T> {
    from: T,
    target: T,
    current: T,
    elapsed: f32,
    duration: f32,
    easing: Easing,
    reduced_motion: bool,
}

impl<T: Lerp + PartialEq> Animated<T> {
    /// Creates a value already at its target.
    pub fn settled(value: T) -> Self {
        Self {
            from: value,
            target: value,
            current: value,
            elapsed: 0.0,
            duration: 0.0,
            easing: Easing::Linear,
            reduced_motion: false,
        }
    }

    /// Creates a value that animates from `start` to `target`.
    pub fn new(start: T, target: T, duration: std::time::Duration, easing: Easing) -> Self {
        Self {
            from: start,
            target,
            current: start,
            elapsed: 0.0,
            duration: duration.as_secs_f32(),
            easing,
            reduced_motion: false,
        }
    }

    /// Disables animation, jumping straight to each new target.
    pub fn reduce_motion(mut self, reduced: bool) -> Self {
        self.reduced_motion = reduced;
        if reduced {
            self.current = self.target;
            self.from = self.target;
            self.elapsed = self.duration;
        }
        self
    }

    /// Starts moving toward a new target from the current value.
    pub fn retarget(&mut self, target: T) {
        if target == self.target {
            return;
        }
        self.from = self.current;
        self.target = target;
        self.elapsed = 0.0;
        if self.reduced_motion || self.duration == 0.0 {
            self.current = target;
            self.elapsed = self.duration;
        }
    }

    /// Advances by a time delta and returns the current value.
    pub fn advance(&mut self, delta: std::time::Duration) -> T {
        if self.elapsed < self.duration {
            self.elapsed = (self.elapsed + delta.as_secs_f32()).min(self.duration);
            let progress = if self.duration == 0.0 {
                1.0
            } else {
                self.elapsed / self.duration
            };
            self.current = self.from.lerp(self.target, self.easing.apply(progress));
        }
        self.current
    }

    /// Returns the current value without advancing.
    pub fn value(&self) -> T {
        self.current
    }

    /// Returns the target value.
    pub fn target(&self) -> T {
        self.target
    }

    /// Reports whether the value has reached its target.
    pub fn is_settled(&self) -> bool {
        self.current == self.target || self.elapsed >= self.duration
    }
}
