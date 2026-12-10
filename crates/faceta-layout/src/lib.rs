//! Portable layout solving independent of widgets and presentation backends.
//!
//! Shared spaces and lengths come from `faceta-style`. This crate adds layout
//! intent, the measurement contract, and an optional Taffy-backed solver that
//! runs without a window, fonts, or GPU.

mod geometry;
mod hit;
mod style;

pub use faceta_style::{Align, Axis, Insets, Length, LengthError, Size};
pub use geometry::{Available, Bounds, LayoutItem, LayoutResult, Measure};
pub use hit::{EMPTY, Point, Region, hit};
pub use style::{Dimension, Distribution, Flex, Flow, Grid, LayoutStyle, Position, Track};

#[cfg(feature = "engine")]
mod engine;
#[cfg(feature = "engine")]
pub use engine::{
    LayoutError, LayoutTree, ScrollNode, SolveWork, SolverError, Synced, apply_scroll, solve,
};
