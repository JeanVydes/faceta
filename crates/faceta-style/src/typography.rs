//! Portable text style values.
//!
//! Typography describes intent: a relative size, a weight, an alignment, and a
//! color role. A presenter maps it to fonts and shaped runs, which this crate
//! deliberately does not know about.

use super::{Align, Color, Length};

/// A relative text size in logical units.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TextStyle {
    /// Em size in logical units, or inherited when absent.
    pub size: Option<Length>,
    /// Stroke weight.
    pub weight: Weight,
    /// Horizontal alignment within the text box.
    pub align: Align,
    /// Text color, or inherited when absent.
    pub color: Option<Color>,
    /// Extra spacing between lines in logical units.
    pub line_gap: Length,
}

/// The thickness of glyph strokes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Weight {
    /// Thin strokes.
    Light,
    /// Regular body text.
    #[default]
    Regular,
    /// Emphasized text.
    Medium,
    /// Strong emphasis or headings.
    Bold,
}

impl TextStyle {
    /// Creates a style that inherits size and color and aligns to the start.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the em size.
    pub fn size(mut self, size: Length) -> Self {
        self.size = Some(size);
        self
    }

    /// Sets the stroke weight.
    pub fn weight(mut self, weight: Weight) -> Self {
        self.weight = weight;
        self
    }

    /// Sets the horizontal alignment.
    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }

    /// Sets the text color.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Sets the extra line spacing.
    pub fn line_gap(mut self, gap: Length) -> Self {
        self.line_gap = gap;
        self
    }
}
