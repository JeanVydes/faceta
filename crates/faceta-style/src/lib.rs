//! Component-agnostic style vocabulary.
//!
//! This crate owns the values a visual description is made of: logical
//! lengths, boxes, colors, borders, direction and alignment, and the resolved
//! [`Style`]. It knows nothing about nodes, controls, layout algorithms, or
//! presenters, so an application can describe any piece of an interface with
//! it.

mod direction;
mod geometry;
mod typography;
mod visual;

pub use direction::{Align, Axis};
pub use geometry::{Insets, Length, LengthError, Size};
pub use typography::{TextStyle, Weight};
pub use visual::{Border, Color, OpacityError, Style};
