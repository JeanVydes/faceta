//! Rich text: one paragraph made of spans with their own styles.
//!
//! A span is the smallest unit a shaper can style independently. Bold words,
//! inline code, and links inside a sentence are spans of the same paragraph,
//! so the node keeps one layout box while its text carries several styles.

use faceta_style::TextStyle;

/// A run of text sharing one style.
#[derive(Clone, Debug, PartialEq)]
pub struct TextSpan {
    text: String,
    style: TextStyle,
}

impl TextSpan {
    /// Creates a span with an explicit style.
    pub fn new(text: impl Into<String>, style: TextStyle) -> Self {
        Self {
            text: text.into(),
            style,
        }
    }

    /// Returns the span's text.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Returns the span's style.
    pub fn style(&self) -> &TextStyle {
        &self.style
    }
}

/// An ordered sequence of spans forming one text value.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RichText {
    spans: Vec<TextSpan>,
}

impl RichText {
    /// Creates an empty text.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a span.
    pub fn push(mut self, span: TextSpan) -> Self {
        self.spans.push(span);
        self
    }

    /// Appends plain text in the given style.
    pub fn text(self, text: impl Into<String>, style: TextStyle) -> Self {
        self.push(TextSpan::new(text, style))
    }

    /// Returns the spans in order.
    pub fn spans(&self) -> &[TextSpan] {
        &self.spans
    }

    /// Returns the concatenated plain text.
    pub fn plain(&self) -> String {
        self.spans.iter().map(TextSpan::text).collect()
    }

    /// Returns the byte range of each span in the concatenated text.
    pub fn ranges(&self) -> Vec<std::ops::Range<usize>> {
        let mut ranges = Vec::with_capacity(self.spans.len());
        let mut offset = 0;
        for span in &self.spans {
            let end = offset + span.text.len();
            ranges.push(offset..end);
            offset = end;
        }
        ranges
    }

    /// Reports whether there is no span with text.
    pub fn is_empty(&self) -> bool {
        self.spans.iter().all(|span| span.text.is_empty())
    }
}
