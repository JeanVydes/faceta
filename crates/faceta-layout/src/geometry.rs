//! Spatial constraints and resolved geometry for the layout solver.

use faceta_style::{Length, Size};

/// Space the solver offers along an axis during intrinsic measurement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Available {
    /// A concrete constraint in logical units.
    Definite(f32),
    /// The smallest intrinsic contribution.
    MinContent,
    /// The preferred unconstrained intrinsic contribution.
    MaxContent,
}

/// Constraints supplied to an application's leaf measurement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measure {
    /// Dimensions already fixed by the solver, in logical units.
    pub known: Size<Option<f32>>,
    /// Available space for axes that need an intrinsic size.
    pub available: Size<Available>,
}

/// A solved box in logical units relative to the viewport origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    /// Horizontal origin.
    pub x: f32,
    /// Vertical origin.
    pub y: f32,
    /// Border-box size.
    pub size: Size<Length>,
}
