//! The confirmed text, its selection, and its revision.

use std::ops::Range;

/// A confirmed text value with a selection and a monotonic revision.
///
/// Every accepted change increments the revision. Callers that hold a range
/// from an older revision must revalidate before editing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Document {
    text: String,
    selection: Selection,
    revision: u64,
}

impl Document {
    /// Creates a document with the caret at the start.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            selection: Selection::caret(0),
            revision: 0,
        }
    }

    /// Returns the confirmed text.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Returns the current selection.
    pub fn selection(&self) -> Selection {
        self.selection
    }

    /// Returns the confirmed document revision.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Replaces the selection with a caret at a UTF-8 boundary.
    ///
    /// # Errors
    ///
    /// Rejects an offset that is out of range or not a character boundary.
    pub fn move_caret(&mut self, offset: usize) -> Result<(), DocumentError> {
        Self::check(&self.text, offset)?;
        self.selection = Selection::caret(offset);
        Ok(())
    }

    /// Selects a range of the document.
    ///
    /// # Errors
    ///
    /// Rejects reversed, out-of-range, or non-boundary ranges.
    pub fn select(&mut self, range: Range<usize>) -> Result<(), DocumentError> {
        Self::validate(&self.text, &range)?;
        self.selection = Selection {
            anchor: range.start,
            focus: range.end,
        };
        Ok(())
    }

    /// Replaces the whole confirmed value, keeping a clamped caret.
    ///
    /// A controlled update from the application goes through this method. It
    /// increments the revision so stale edits are rejected.
    pub fn replace_all(&mut self, text: impl Into<String>) {
        self.text = text.into();
        let caret = self.selection.focus.min(self.text.len());
        let caret = floor_boundary(&self.text, caret);
        self.selection = Selection::caret(caret);
        self.revision = self.revision.saturating_add(1);
    }

    /// Applies an accepted replacement and moves the caret after it.
    pub(crate) fn apply(&mut self, range: Range<usize>, replacement: &str) -> usize {
        self.text.replace_range(range.clone(), replacement);
        let caret = range.start + replacement.len();
        self.selection = Selection::caret(caret);
        self.revision = self.revision.saturating_add(1);
        caret
    }

    /// The selected byte range in document order.
    pub fn range(&self) -> Range<usize> {
        self.selection.range()
    }

    /// Returns the selected text.
    pub fn selected_text(&self) -> &str {
        let range = self.range();
        self.text.get(range).unwrap_or("")
    }

    pub(crate) fn check(text: &str, offset: usize) -> Result<(), DocumentError> {
        if offset > text.len() {
            return Err(DocumentError::OutOfRange { offset });
        }
        if !text.is_char_boundary(offset) {
            return Err(DocumentError::NotBoundary { offset });
        }
        Ok(())
    }

    pub(crate) fn validate(text: &str, range: &Range<usize>) -> Result<(), DocumentError> {
        if range.start > range.end {
            return Err(DocumentError::Reversed {
                start: range.start,
                end: range.end,
            });
        }
        Self::check(text, range.start)?;
        Self::check(text, range.end)
    }
}

/// Rounds an offset down to the nearest character boundary.
pub(crate) fn floor_boundary(text: &str, offset: usize) -> usize {
    let mut offset = offset.min(text.len());
    while offset > 0 && !text.is_char_boundary(offset) {
        offset -= 1;
    }
    offset
}

/// A directional selection: `anchor` stays, `focus` moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selection {
    anchor: usize,
    focus: usize,
}

impl Selection {
    /// Creates a collapsed selection at an offset.
    pub const fn caret(offset: usize) -> Self {
        Self {
            anchor: offset,
            focus: offset,
        }
    }

    /// Returns the fixed end of the selection.
    pub const fn anchor(self) -> usize {
        self.anchor
    }

    /// Returns the moving end of the selection.
    pub const fn focus(self) -> usize {
        self.focus
    }

    /// Returns the range in document order.
    pub fn range(self) -> Range<usize> {
        self.anchor.min(self.focus)..self.anchor.max(self.focus)
    }

    /// Reports whether the selection is empty.
    pub const fn is_collapsed(self) -> bool {
        self.anchor == self.focus
    }
}

/// An offset or range did not fit the confirmed text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum DocumentError {
    /// The offset is past the end of the text.
    #[error("offset {offset} is past the end of the document")]
    OutOfRange {
        /// Rejected offset.
        offset: usize,
    },
    /// The offset falls inside a multi-byte character.
    #[error("offset {offset} is not a UTF-8 character boundary")]
    NotBoundary {
        /// Rejected offset.
        offset: usize,
    },
    /// The range end preceded its start.
    #[error("range {start}..{end} is reversed")]
    Reversed {
        /// Range start.
        start: usize,
        /// Range end.
        end: usize,
    },
}
