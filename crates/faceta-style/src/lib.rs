//! Component-agnostic style vocabulary.
//!
//! This crate owns the values a visual description is made of: logical
//! lengths, boxes, colors, borders, direction and alignment, and the resolved
//! [`Style`]. It knows nothing about nodes, controls, layout algorithms, or
//! presenters, so an application can describe any piece of an interface with
//! it.

mod animation;
mod direction;
mod geometry;
mod theme;
mod transition;
mod typography;
mod visual;

pub use animation::{Animated, Easing, Lerp};
pub use direction::{Align, Axis};
pub use geometry::{Insets, Length, LengthError, Size};
pub use theme::{ColorToken, StateStyle, Theme, VisualState};
pub use transition::{Fade, Property, Transition, Transitions};
pub use typography::{Decoration, FontStyle, TextOverflow, TextStyle, Weight, Wrap};
pub use visual::{
    Border, BorderStyle, Color, Gradient, GradientKind, OpacityError, Overflow, Shadow, Stop, Style,
};
