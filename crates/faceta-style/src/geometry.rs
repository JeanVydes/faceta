//! Logical lengths and box-shaped values shared by style and layout.

use std::{error::Error, fmt};

/// A finite, nonnegative distance in logical units.
///
/// Logical units are resolution independent. A presenter maps them to its
/// own coordinate space, such as device pixels or terminal cells.
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
pub struct Length(f32);

impl Length {
    /// Zero logical units.
    pub const ZERO: Self = Self(0.0);

    /// Constructs a whole logical length.
    pub const fn units(value: u16) -> Self {
        Self(value as f32)
    }

    /// Constructs a fractional logical length.
    ///
    /// # Errors
    ///
    /// Rejects negative, infinite, and NaN inputs.
    pub fn new(value: f32) -> Result<Self, LengthError> {
        if value.is_finite() && value >= 0.0 {
            Ok(Self(value))
        } else {
            Err(LengthError)
        }
    }

    /// Returns the length in logical units.
    pub const fn get(self) -> f32 {
        self.0
    }
}

/// A distance could not be represented as a logical length.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LengthError;

impl fmt::Display for LengthError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str("length must be finite and nonnegative")
    }
}

impl Error for LengthError {}

/// One value for each physical axis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Size<T> {
    /// Horizontal value.
    pub width: T,
    /// Vertical value.
    pub height: T,
}

impl<T> Size<T> {
    /// Combines horizontal and vertical values.
    pub const fn new(width: T, height: T) -> Self {
        Self { width, height }
    }
}

/// Space along the four sides of a box.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Insets<T> {
    /// Left side.
    pub left: T,
    /// Right side.
    pub right: T,
    /// Top side.
    pub top: T,
    /// Bottom side.
    pub bottom: T,
}

impl<T: Copy> Insets<T> {
    /// Applies the same value to every side.
    pub const fn all(value: T) -> Self {
        Self {
            left: value,
            right: value,
            top: value,
            bottom: value,
        }
    }
}

impl<T: Copy> Insets<T> {
    /// Applies values in CSS order: top, right, bottom, left.
    pub const fn new(top: T, right: T, bottom: T, left: T) -> Self {
        Self {
            left,
            right,
            top,
            bottom,
        }
    }
}
