//! Native text shaping and measurement through Parley.
//!
//! Text is shaped into positioned lines with real glyph advances, so widths
//! come from the font rather than from an estimate. This module owns only the
//! shaping result; painting belongs to the renderer.

use faceta_style::{Length, TextOverflow, TextStyle, Weight};
use parley::{
    Alignment, AlignmentOptions, FontStyle as ParleyFontStyle, FontWeight, StyleProperty,
};

/// One shaped line of text.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// Text of the line.
    pub text: String,
    /// Baseline offset from the top of the layout.
    pub baseline: f32,
    /// Top of the line box, in layout coordinates.
    ///
    /// A line's box spans `top..top + height`; its baseline sits inside it.
    pub top: f32,
    /// Height of this line's box.
    pub height: f32,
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
    /// Positioned glyphs ready for a rasterizer, in paint order.
    pub glyphs: Vec<ShapedGlyph>,
    /// Font file the glyphs refer to, if any.
    pub font: Option<parley::FontData>,
}

/// One positioned glyph from a shaped run.
#[derive(Clone, Debug, PartialEq)]
pub struct ShapedGlyph {
    /// Glyph identifier in the font.
    pub id: u16,
    /// Horizontal origin in layout coordinates.
    pub x: f32,
    /// Vertical origin in layout coordinates.
    pub y: f32,
    /// Index of the span style that produced this glyph.
    pub style_index: u16,
    /// Font face that owns this glyph, including fallback faces.
    pub font: parley::FontData,
    /// Em size used to shape the glyph.
    pub size: f32,
    /// Foreground used by the glyph run.
    pub color: faceta_style::Color,
}

impl TextLayout {
    /// Returns the glyph identifiers in paint order, for tests.
    pub fn glyph_ids(&self) -> Vec<u16> {
        self.glyphs.iter().map(|glyph| glyph.id).collect()
    }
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

/// A rectangle in logical text-layout coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CaretRect {
    /// Left edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Width, normally the caret thickness.
    pub width: f32,
    /// Height of the line.
    pub height: f32,
}

impl CaretRect {
    /// Returns the vertical center, where candidate windows are usually placed.
    pub fn center_y(self) -> f32 {
        self.y + self.height / 2.0
    }
}

/// A text value could not be shaped.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum TextError {
    /// The requested size was not a valid length.
    #[error("invalid text size")]
    InvalidSize,
    /// No font could be loaded for shaping.
    #[error("no font is available for shaping")]
    NoFont,
}

/// Shapes text at a maximum width using the style's size, weight, and alignment.
///
/// # Errors
///
/// Returns [`TextError::InvalidSize`] when the style's size cannot be
/// represented as a layout length.
pub fn shape(text: &str, style: &TextStyle, max_width: Length) -> Result<TextLayout, TextError> {
    shape_rich(&[(text.to_owned(), *style)], max_width)
}

/// Measures the advance width of `text` with the given span styles.
fn measure_width(
    text: &str,
    spans: &[(String, TextStyle)],
    style: &TextStyle,
    fonts: &mut parley::FontContext,
    layouts: &mut parley::LayoutContext<[u8; 4]>,
) -> f32 {
    let size = style.size.unwrap_or(Length::units(14)).get();
    let mut builder = layouts.ranged_builder(fonts, text, 1.0, true);
    builder.push_default(StyleProperty::FontSize(size));
    builder.push_default(StyleProperty::FontFamily(super::fonts::family(None)));
    builder.push_default(StyleProperty::FontWeight(match style.weight {
        Weight::Light => FontWeight::LIGHT,
        Weight::Regular => FontWeight::NORMAL,
        Weight::Medium => FontWeight::MEDIUM,
        Weight::Bold => FontWeight::BOLD,
    }));
    // Span ranges are byte offsets into the untruncated text, so they are
    // clipped to what survives the cut.
    let mut offset = 0;
    for (span, span_style) in spans {
        let start = offset.min(text.len());
        offset += span.len();
        let end = offset.min(text.len());
        if start >= end {
            continue;
        }
        let range = start..end;
        builder.push(
            StyleProperty::FontSize(span_style.size.unwrap_or(Length::units(14)).get()),
            range.clone(),
        );
        builder.push(
            StyleProperty::FontWeight(match span_style.weight {
                Weight::Light => FontWeight::LIGHT,
                Weight::Regular => FontWeight::NORMAL,
                Weight::Medium => FontWeight::MEDIUM,
                Weight::Bold => FontWeight::BOLD,
            }),
            range.clone(),
        );
        if let Some(family) = span_style.family {
            builder.push(
                StyleProperty::FontFamily(super::fonts::family(Some(family))),
                range,
            );
        }
    }
    builder.push_default(StyleProperty::TextWrapMode(parley::TextWrapMode::NoWrap));
    let mut layout = builder.build(text);
    layout.break_all_lines(None);
    layout.width()
}

/// Returns the longest prefix of `text` that fits with a trailing ellipsis.
fn fit(
    text: &str,
    spans: &[(String, TextStyle)],
    style: &TextStyle,
    max_width: Length,
    fonts: &mut parley::FontContext,
    layouts: &mut parley::LayoutContext<[u8; 4]>,
) -> String {
    let limit = max_width.get();
    if measure_width(text, spans, style, fonts, layouts) <= limit {
        return text.to_owned();
    }
    let boundaries: Vec<usize> = text
        .char_indices()
        .map(|(index, _)| index)
        .chain(std::iter::once(text.len()))
        .collect();
    let (mut low, mut high) = (0_usize, boundaries.len() - 1);
    while low < high {
        let middle = (low + high).div_ceil(2);
        let end = boundaries.get(middle).copied().unwrap_or(text.len());
        let prefix = text.get(..end).unwrap_or_default();
        let candidate = format!("{prefix}…");
        if measure_width(&candidate, spans, style, fonts, layouts) <= limit {
            low = middle;
        } else {
            high = middle.saturating_sub(1);
        }
    }
    let end = boundaries.get(low).copied().unwrap_or_default();
    format!("{}…", text.get(..end).unwrap_or_default())
}

/// Shapes several styled spans as one paragraph.
///
/// Each span keeps its own size, weight, slant, decoration, and color while
/// the whole value wraps as a single line box. The returned glyphs carry the
/// style index Parley assigned, so a painter can color them span by span.
///
/// # Errors
///
/// Returns [`TextError::InvalidSize`] when any span's size is invalid.
pub fn shape_rich(
    spans: &[(String, TextStyle)],
    max_width: Length,
) -> Result<TextLayout, TextError> {
    let full: String = spans.iter().map(|(text, _)| text.as_str()).collect();
    let first = spans.first().map(|(_, style)| *style).unwrap_or_default();
    let size = first.size.unwrap_or(Length::units(14)).get();
    for (_, style) in spans {
        let size = style.size.unwrap_or(Length::units(14)).get();
        if !size.is_finite() || size <= 0.0 {
            return Err(TextError::InvalidSize);
        }
    }
    if !size.is_finite() || size <= 0.0 {
        return Err(TextError::InvalidSize);
    }
    let style = &first;

    super::fonts::with_context(|fonts, layouts| {
        // A shortened line is the longest prefix that still fits next to an
        // ellipsis. Measuring candidates keeps the result exact instead of
        // guessing an average advance.
        let text = if style.overflow == TextOverflow::Ellipsis && max_width.get() > 0.0 {
            fit(&full, spans, style, max_width, fonts, layouts)
        } else {
            full
        };
        let text_ref: &str = &text;
        let mut builder = layouts.ranged_builder(fonts, text_ref, 1.0, true);
        builder.push_default(StyleProperty::FontSize(size));
        if let Some(height) = style.line_height {
            builder.push_default(StyleProperty::LineHeight(parley::LineHeight::Absolute(
                height.get(),
            )));
        }
        builder.push_default(StyleProperty::Brush(color_brush(
            style.color.unwrap_or(faceta_style::Color::BLACK),
        )));
        builder.push_default(StyleProperty::FontFamily(super::fonts::family(None)));
        builder.push_default(StyleProperty::FontWeight(match style.weight {
            Weight::Light => FontWeight::LIGHT,
            Weight::Regular => FontWeight::NORMAL,
            Weight::Medium => FontWeight::MEDIUM,
            Weight::Bold => FontWeight::BOLD,
        }));
        builder.push_default(StyleProperty::FontStyle(match style.style {
            faceta_style::FontStyle::Normal => ParleyFontStyle::Normal,
            faceta_style::FontStyle::Italic => ParleyFontStyle::Italic,
            faceta_style::FontStyle::Oblique => ParleyFontStyle::Oblique(None),
        }));
        if style.decoration.underlines() {
            builder.push_default(StyleProperty::Underline(true));
        }
        if style.decoration.strikes() {
            builder.push_default(StyleProperty::Strikethrough(true));
        }
        if let Some(family) = style.family {
            builder.push_default(StyleProperty::FontFamily(super::fonts::family(Some(
                family,
            ))));
        }
        // Per-span overrides. The range is in bytes of the concatenated text.
        let mut offset = 0;
        for (span, span_style) in spans {
            let range = offset..offset + span.len();
            offset = range.end;
            if span.is_empty() {
                continue;
            }
            let span_size = span_style.size.unwrap_or(Length::units(14)).get();
            builder.push(StyleProperty::FontSize(span_size), range.clone());
            builder.push(
                StyleProperty::FontWeight(match span_style.weight {
                    Weight::Light => FontWeight::LIGHT,
                    Weight::Regular => FontWeight::NORMAL,
                    Weight::Medium => FontWeight::MEDIUM,
                    Weight::Bold => FontWeight::BOLD,
                }),
                range.clone(),
            );
            builder.push(
                StyleProperty::FontStyle(match span_style.style {
                    faceta_style::FontStyle::Normal => ParleyFontStyle::Normal,
                    faceta_style::FontStyle::Italic => ParleyFontStyle::Italic,
                    faceta_style::FontStyle::Oblique => ParleyFontStyle::Oblique(None),
                }),
                range.clone(),
            );
            builder.push(
                StyleProperty::Underline(span_style.decoration.underlines()),
                range.clone(),
            );
            builder.push(
                StyleProperty::Strikethrough(span_style.decoration.strikes()),
                range.clone(),
            );
            if let Some(color) = span_style.color {
                builder.push(StyleProperty::Brush(color_brush(color)), range.clone());
            }
            if let Some(family) = span_style.family {
                builder.push(
                    StyleProperty::FontFamily(super::fonts::family(Some(family))),
                    range.clone(),
                );
            }
        }
        // Wrap behavior follows the CSS families the style names.
        builder.push_default(StyleProperty::TextWrapMode(match style.wrap {
            faceta_style::Wrap::Word
            | faceta_style::Wrap::BreakWord
            | faceta_style::Wrap::Anywhere
            | faceta_style::Wrap::Pre => parley::TextWrapMode::Wrap,
            faceta_style::Wrap::None | faceta_style::Wrap::PreNoWrap => {
                parley::TextWrapMode::NoWrap
            }
            // The enum is non_exhaustive: a future mode wraps by default.
            _ => parley::TextWrapMode::Wrap,
        }));
        builder.push_default(StyleProperty::OverflowWrap(match style.wrap {
            faceta_style::Wrap::BreakWord => parley::OverflowWrap::BreakWord,
            faceta_style::Wrap::Anywhere => parley::OverflowWrap::Anywhere,
            _ => parley::OverflowWrap::Normal,
        }));
        let mut layout = builder.build(text_ref);
        let limit = style.wrap.wraps().then_some(max_width.get());
        layout.break_all_lines(limit);
        layout.align(
            match style.align {
                faceta_style::Align::Start | faceta_style::Align::Stretch => Alignment::Start,
                faceta_style::Align::Center => Alignment::Center,
                faceta_style::Align::End => Alignment::End,
            },
            AlignmentOptions::default(),
        );

        let mut lines = Vec::new();
        for line in layout.lines() {
            // Runs carry byte ranges into the source, so the line text is a slice
            // of the original rather than a per-glyph reconstruction.
            let range = line.text_range();
            let text = text_ref.get(range.clone()).unwrap_or_default().to_owned();
            let width = line
                .items()
                .filter_map(|item| match item {
                    parley::PositionedLayoutItem::GlyphRun(run) => {
                        Some(run.offset() + run.advance())
                    }
                    _ => None,
                })
                .fold(0.0_f32, f32::max);
            lines.push(Line {
                text,
                baseline: line.metrics().baseline,
                top: line.metrics().block_min_coord,
                height: line.metrics().line_height,
                width,
            });
        }
        let line_height = lines
            .first()
            .map_or(size * 1.2, |_| layout.height() / lines.len().max(1) as f32);

        // Positioned glyphs are what a rasterizer consumes, so they are
        // captured here while the layout is alive.
        let mut glyphs = Vec::new();
        let mut font = None;
        for line in layout.lines() {
            for item in line.items() {
                if let parley::PositionedLayoutItem::GlyphRun(run) = item {
                    let source = run.run();
                    let face = source.font().clone();
                    if font.is_none() {
                        font = Some(face.clone());
                    }
                    let [r, g, b, a] = run.style().brush;
                    glyphs.extend(run.positioned_glyphs().map(|glyph| ShapedGlyph {
                        id: u16::try_from(glyph.id).unwrap_or(u16::MAX),
                        x: glyph.x,
                        y: glyph.y,
                        style_index: glyph.style_index,
                        font: face.clone(),
                        size: source.font_size(),
                        color: faceta_style::Color::rgba(r, g, b, a),
                    }));
                }
            }
        }
        TextLayout {
            lines,
            line_height,
            glyphs,
            font,
        }
    })
}

/// Computes the caret rectangle at a byte offset.
///
/// The offset must be a UTF-8 boundary; it is clamped into range otherwise.
/// The result is in the same coordinate space as [`TextLayout`], so a
/// presenter adds the text box origin to place it on screen.
///
/// # Errors
///
/// Returns [`TextError::InvalidSize`] for an invalid style size.
pub fn caret(
    text: &str,
    style: &TextStyle,
    max_width: Length,
    offset: usize,
) -> Result<CaretRect, TextError> {
    let size = style.size.unwrap_or(Length::units(14)).get();
    if !size.is_finite() || size <= 0.0 {
        return Err(TextError::InvalidSize);
    }
    let offset = offset.min(text.len());
    super::fonts::with_context(|fonts, layouts| {
        let mut builder = layouts.ranged_builder(fonts, text, 1.0, true);
        builder.push_default(StyleProperty::FontSize(size));
        if let Some(height) = style.line_height {
            builder.push_default(StyleProperty::LineHeight(parley::LineHeight::Absolute(
                height.get(),
            )));
        }
        builder.push_default(StyleProperty::FontFamily(super::fonts::family(None)));
        let mut layout = builder.build(text);
        layout.break_all_lines(Some(max_width.get()));
        let cursor =
            parley::editing::Cursor::from_byte_index(&layout, offset, parley::Affinity::Downstream);
        let geometry = cursor.geometry(&layout, 1.0);
        CaretRect {
            x: geometry.x0 as f32,
            y: geometry.y0 as f32,
            width: (geometry.x1 - geometry.x0) as f32,
            height: (geometry.y1 - geometry.y0) as f32,
        }
    })
}

/// Encodes a Faceta color as Parley's default brush type.
pub fn color_brush(color: faceta_style::Color) -> [u8; 4] {
    [color.red(), color.green(), color.blue(), color.alpha()]
}
