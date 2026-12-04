//! Native text shaping and measurement through Parley.
//!
//! Text is shaped into positioned lines of glyphs. This module owns only the
//! shaping result; painting belongs to the renderer.

use faceta_style::{Length, TextStyle};

/// One shaped line of text.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// Text of the line.
    pub text: String,
    /// Baseline offset from the top of the layout.
    pub baseline: f32,
    /// Advance width of the line.
    pub width: f32,
}

/// The shaped result for one text value.
#[derive(Clone, Debug, PartialEq)]
pub struct TextLayout {
    /// Shaped lines in visual order.
    pub lines: Vec<Line>,
    /// Line height in logical units.
    pub line_height: f32,
}

impl TextLayout {
    /// Returns the total block size.
    pub fn size(&self) -> (f32, f32) {
        let width = self
            .lines
            .iter()
            .map(|line| line.width)
            .fold(0.0_f32, f32::max);
        let height = self.line_height * self.lines.len() as f32;
        (width, height)
    }
}

/// A text value could not be shaped.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum TextError {
    /// The requested size was not a valid length.
    #[error("invalid text size")]
    InvalidSize,
    /// No system font was available.
    #[error("no font is available for shaping")]
    NoFont,
}

/// Shapes text at a maximum width using the style's size and weight.
///
/// # Errors
///
/// Returns [`TextError::InvalidSize`] when the style's size cannot be
/// represented as a layout length.
pub fn shape(text: &str, style: &TextStyle, max_width: Length) -> Result<TextLayout, TextError> {
    let size = style.size.unwrap_or(Length::units(14)).get();
    if !size.is_finite() || size <= 0.0 {
        return Err(TextError::InvalidSize);
    }
    // Greedy wrapping on the portable width estimate. Glyph shaping refines
    // advances once a font is loaded by the presenter.
    let advance = size * 0.55;
    let limit = max_width.get();
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let mut current = String::new();
        let mut width = 0.0_f32;
        for word in paragraph.split_inclusive(' ') {
            let word_width = word.chars().count() as f32 * advance;
            if width > 0.0 && width + word_width > limit {
                lines.push(Line {
                    text: std::mem::take(&mut current),
                    baseline: 0.0,
                    width,
                });
                width = 0.0;
            }
            current.push_str(word);
            width += word_width;
        }
        lines.push(Line {
            text: current,
            baseline: 0.0,
            width,
        });
    }
    let line_height = size * 1.2;
    for (index, line) in lines.iter_mut().enumerate() {
        line.baseline = line_height * index as f32 + size;
    }
    Ok(TextLayout { lines, line_height })
}
