//! Shared direction and alignment vocabulary.
//!
//! These concepts are not owned by layout. Text, gradients, scrolling, and
//! overlays all describe an orientation or an alignment, so they live with
//! the rest of the component-agnostic visual vocabulary.

/// A physical orientation along one axis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Axis {
    /// Left to right.
    Horizontal,
    /// Top to bottom.
    #[default]
    Vertical,
}

impl Axis {
    /// Returns the other orientation.
    pub const fn cross(self) -> Self {
        match self {
            Self::Horizontal => Self::Vertical,
            Self::Vertical => Self::Horizontal,
        }
    }
}

/// Placement along an axis or within a box.
///
/// Consumers use the variants their domain supports. Layout uses every
/// variant, including [`Align::Stretch`]; text uses the leading, centered,
/// and trailing cases.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Align {
    /// Place at the leading edge.
    Start,
    /// Center in the available space.
    Center,
    /// Place at the trailing edge.
    End,
    /// Fill the available space when the size is automatic.
    #[default]
    Stretch,
}
