//! Portable text style values.
//!
//! Typography describes intent: a relative size, a weight, an alignment, and a
//! color role. A presenter maps it to fonts and shaped runs, which this crate
//! deliberately does not know about.

use super::{Align, Color, Length};

/// How text wraps when it exceeds its box, mirroring the CSS `white-space`,
/// `overflow-wrap`, and `word-break` families.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Wrap {
    /// Wrap at word boundaries and keep a word intact if it fits.
    /// This is CSS `white-space: normal; overflow-wrap: normal`.
    #[default]
    Word,
    /// Never wrap; text may overflow its box.
    /// CSS `white-space: nowrap`.
    None,
    /// Wrap at word boundaries, and break a too-long word anywhere.
    /// CSS `overflow-wrap: break-word`.
    BreakWord,
    /// Break anywhere, even mid-word, as soon as a line is full.
    /// CSS `overflow-wrap: anywhere`.
    Anywhere,
    /// Preserve spaces and newlines and wrap only on explicit breaks.
    /// CSS `white-space: pre-wrap`.
    Pre,
    /// Preserve spaces and newlines without wrapping.
    /// CSS `white-space: pre`.
    PreNoWrap,
}

impl Wrap {
    /// Whether the shaper may wrap at soft break opportunities.
    pub const fn wraps(self) -> bool {
        matches!(
            self,
            Self::Word | Self::BreakWord | Self::Anywhere | Self::Pre
        )
    }

    /// Whether runs of whitespace collapse into one space.
    ///
    /// `Pre` and `PreNoWrap` preserve whitespace, but the current shaping
    /// path always collapses it; the flag is exposed for callers that render
    /// preserved text themselves.
    pub const fn collapses(self) -> bool {
        !matches!(self, Self::Pre | Self::PreNoWrap)
    }
}

/// What happens to text that does not fit its box.
///
/// This is the CSS `text-overflow` family. It only matters for a line that
/// cannot wrap, so it pairs with [`Wrap::None`] or with a box that limits the
/// paragraph to one line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TextOverflow {
    /// Draw the text and let the box clip it.
    /// CSS `text-overflow: clip`.
    #[default]
    Clip,
    /// End the line with an ellipsis at the last character that fits.
    /// CSS `text-overflow: ellipsis`.
    Ellipsis,
}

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
    /// Explicit line height, or the font metrics when unset.
    pub line_height: Option<Length>,
    /// Line-breaking behavior.
    pub wrap: Wrap,
    /// Slant of the glyphs.
    pub style: FontStyle,
    /// Underline, strike, or none.
    pub decoration: Decoration,
    /// Family name, or the presenter's default when absent.
    pub family: Option<&'static str>,
    /// How text that does not fit is shortened.
    pub overflow: TextOverflow,
}

/// The slant of a font.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FontStyle {
    /// Upright glyphs.
    #[default]
    Normal,
    /// Cursive slant.
    Italic,
    /// Slanted without a separate design.
    Oblique,
}

/// A line decoration drawn with the text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Decoration {
    /// No decoration.
    #[default]
    None,
    /// A line under the baseline.
    Underline,
    /// A line through the middle of the text.
    LineThrough,
}

impl Decoration {
    /// Reports whether an underline is drawn.
    pub const fn underlines(self) -> bool {
        matches!(self, Self::Underline)
    }

    /// Reports whether a strikethrough is drawn.
    pub const fn strikes(self) -> bool {
        matches!(self, Self::LineThrough)
    }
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

    /// Sets the height of each line box.
    pub fn line_height(mut self, height: Length) -> Self {
        self.line_height = Some(height);
        self
    }

    /// Sets the line-breaking behavior.
    pub fn wrap(mut self, wrap: Wrap) -> Self {
        self.wrap = wrap;
        self
    }

    /// Sets how text that does not fit is shortened.
    pub fn overflow(mut self, overflow: TextOverflow) -> Self {
        self.overflow = overflow;
        self
    }

    /// Sets the font slant.
    pub fn style(mut self, style: FontStyle) -> Self {
        self.style = style;
        self
    }

    /// Sets the line decoration.
    pub fn decoration(mut self, decoration: Decoration) -> Self {
        self.decoration = decoration;
        self
    }

    /// Sets a font family by name.
    pub fn family(mut self, family: &'static str) -> Self {
        self.family = Some(family);
        self
    }
}
