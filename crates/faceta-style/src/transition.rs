//! Declarative transitions between style values.
//!
//! A transition names what changed and how long the change takes to settle.
//! The engine here is pure: it advances with a time delta from the host clock,
//! so the same inputs always produce the same frame. Presenters decide which
//! property to read; nothing in this module knows about nodes or painting.

use std::time::Duration;

use super::{Animated, Color, Easing, Length, Lerp};

/// The style properties a transition can animate.
///
/// This is the CSS `transition-property` list reduced to what the style
/// vocabulary expresses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Property {
    /// Opacity of the whole box.
    #[default]
    Opacity,
    /// Background fill.
    Background,
    /// Text color.
    TextColor,
    /// Corner rounding.
    Radius,
    /// Offset along one axis, for enter and exit motion.
    Offset,
}

/// One property's timing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transition {
    /// Property that animates.
    pub property: Property,
    /// How long the change takes.
    pub duration: Duration,
    /// Timing curve.
    pub easing: Easing,
    /// Delay before the change starts.
    pub delay: Duration,
}

impl Transition {
    /// Creates a transition with the given property and duration.
    pub fn new(property: Property, duration: Duration) -> Self {
        Self {
            property,
            duration,
            easing: Easing::EaseOut,
            delay: Duration::ZERO,
        }
    }

    /// Sets the timing curve.
    pub fn easing(mut self, easing: Easing) -> Self {
        self.easing = easing;
        self
    }

    /// Sets the delay before the change starts.
    pub fn delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }
}

/// The value of one transitioned property at a moment in time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fade {
    animated: Animated<f32>,
    delay: Duration,
    waited: Duration,
}

impl Fade {
    /// Creates a fade already at its target.
    pub fn settled(value: f32) -> Self {
        Self {
            animated: Animated::settled(value),
            delay: Duration::ZERO,
            waited: Duration::ZERO,
        }
    }

    /// Creates a fade that starts at `start` and moves to `target`.
    pub fn new(start: f32, target: f32, transition: &Transition) -> Self {
        Self {
            animated: Animated::new(start, target, transition.duration, transition.easing),
            delay: transition.delay,
            waited: Duration::ZERO,
        }
    }

    /// Moves toward a new target, keeping the current value as the start.
    pub fn retarget(&mut self, target: f32) {
        self.animated.retarget(target);
    }

    /// Advances by a time delta and returns the eased value.
    pub fn advance(&mut self, delta: Duration) -> f32 {
        if self.waited < self.delay {
            let remaining = self.delay - self.waited;
            self.waited += delta;
            // A delta that crosses the delay keeps its leftover time.
            if delta < remaining {
                return self.animated.value();
            }
            return self.animated.advance(delta - remaining);
        }
        self.animated.advance(delta)
    }

    /// Returns the current value.
    pub fn value(&self) -> f32 {
        self.animated.value()
    }

    /// Reports whether the value has reached its target.
    pub fn is_settled(&self) -> bool {
        self.animated.is_settled()
    }
}

/// A set of running transitions, advanced together.
///
/// Each property keeps its own curve, exactly like a CSS transition list, and
/// the set reports when everything has settled so a presenter can stop asking
/// for frames.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Transitions {
    entries: Vec<(Property, Fade)>,
}

impl Transitions {
    /// Creates an empty set.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a transition from `start` to `target`, replacing any running one
    /// for the same property.
    pub fn start(&mut self, transition: &Transition, start: f32, target: f32) {
        self.entries
            .retain(|(property, _)| *property != transition.property);
        self.entries
            .push((transition.property, Fade::new(start, target, transition)));
    }

    /// Returns the current value of one property, if it is animating.
    pub fn value(&self, property: Property) -> Option<f32> {
        self.entries
            .iter()
            .find(|(entry, _)| *entry == property)
            .map(|(_, fade)| fade.value())
    }

    /// Advances every running transition by a time delta.
    ///
    /// Settled entries are dropped, so the set empties when the animation is
    /// over.
    pub fn advance(&mut self, delta: Duration) {
        for (_, fade) in &mut self.entries {
            fade.advance(delta);
        }
        self.entries.retain(|(_, fade)| !fade.is_settled());
    }

    /// Reports whether nothing is animating.
    pub fn is_settled(&self) -> bool {
        self.entries.is_empty()
    }

    /// Interpolates a color by a transitioned opacity.
    pub fn fade(from: Color, to: Color, progress: f32) -> Color {
        from.lerp(to, progress)
    }

    /// Interpolates a length by a transitioned offset.
    pub fn slide(from: Length, to: Length, progress: f32) -> Length {
        from.lerp(to, progress)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fade_reaches_its_target_and_settles() {
        let transition = Transition::new(Property::Opacity, Duration::from_millis(100));
        let mut fade = Fade::new(0.0, 1.0, &transition);
        assert_eq!(fade.value(), 0.0);
        let halfway = fade.advance(Duration::from_millis(50));
        assert!(halfway > 0.0 && halfway < 1.0, "eased midpoint: {halfway}");
        assert_eq!(fade.advance(Duration::from_millis(50)), 1.0);
        assert!(fade.is_settled());
    }

    #[test]
    fn a_delay_holds_the_start_value() {
        let transition = Transition::new(Property::Opacity, Duration::from_millis(100))
            .delay(Duration::from_millis(30));
        let mut fade = Fade::new(0.0, 1.0, &transition);
        assert_eq!(fade.advance(Duration::from_millis(20)), 0.0);
        assert!(fade.advance(Duration::from_millis(20)) > 0.0);
    }

    #[test]
    fn a_set_drops_settled_entries() {
        let mut set = Transitions::new();
        let quick = Transition::new(Property::Opacity, Duration::from_millis(10));
        let slow = Transition::new(Property::Offset, Duration::from_millis(100));
        set.start(&quick, 0.0, 1.0);
        set.start(&slow, 8.0, 0.0);
        set.advance(Duration::from_millis(20));
        assert_eq!(set.value(Property::Opacity), None, "the quick one is done");
        assert!(set.value(Property::Offset).is_some());
        assert!(!set.is_settled());
        set.advance(Duration::from_millis(100));
        assert!(set.is_settled());
    }

    #[test]
    fn helpers_interpolate_colors_and_lengths() {
        let color = Transitions::fade(Color::rgb(0, 0, 0), Color::rgb(255, 255, 255), 0.5);
        assert_eq!(color.red(), 128);
        let length = Transitions::slide(Length::units(8), Length::units(0), 0.5);
        assert_eq!(length.get(), 4.0);
    }
}
