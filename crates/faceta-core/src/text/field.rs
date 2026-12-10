//! A complete text field policy over the portable editor.
//!
//! The field owns what a real input needs beyond raw editing: a validated
//! value, a placeholder, multiline behavior, masking of sensitive text, and
//! clipboard commands. It never touches a platform API: copy and paste
//! exchange explicit strings, so the host decides where those come from.

use super::{Document, Edit, EditError, Editor};

/// How a field presents and constrains its value.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FieldOptions {
    /// Placeholder shown when the value is empty.
    pub placeholder: String,
    /// Whether line breaks are accepted.
    pub multiline: bool,
    /// Whether the value is masked in its display form.
    pub sensitive: bool,
    /// Maximum length in characters, or unlimited.
    pub max_chars: Option<usize>,
}

/// Why a field rejected a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum FieldError {
    /// The value exceeded the configured length.
    #[error("the value exceeds the maximum length")]
    TooLong,
    /// A line break was entered in a single-line field.
    #[error("a single-line field does not accept line breaks")]
    NotMultiline,
    /// The underlying editor rejected the edit.
    #[error(transparent)]
    Edit(#[from] EditError),
}

/// A validated text field.
#[derive(Clone, Debug)]
pub struct Field {
    editor: Editor,
    options: FieldOptions,
    error: Option<String>,
}

impl Field {
    /// Creates an empty field with the supplied options.
    pub fn new(options: FieldOptions) -> Self {
        Self {
            editor: Editor::new(Document::new("")),
            options,
            error: None,
        }
    }

    /// Creates a field with an initial value.
    pub fn with_value(value: impl Into<String>, options: FieldOptions) -> Self {
        Self {
            editor: Editor::new(Document::new(value)),
            options,
            error: None,
        }
    }

    /// Returns the confirmed value.
    pub fn value(&self) -> &str {
        self.editor.document().text()
    }

    /// Returns the caret byte offset.
    pub fn caret(&self) -> usize {
        self.editor.document().selection().focus()
    }

    /// Returns the selected byte range.
    pub fn selection(&self) -> std::ops::Range<usize> {
        self.editor.document().range()
    }

    /// Returns the current validation error, if any.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Returns the text a presenter should draw.
    ///
    /// A sensitive field is masked with one bullet per character, and an empty
    /// field shows its placeholder.
    pub fn display(&self) -> String {
        let value = self.value();
        if value.is_empty() {
            return self.options.placeholder.clone();
        }
        if self.options.sensitive {
            return "\u{2022}".repeat(value.chars().count());
        }
        value.to_owned()
    }

    /// Returns the caret byte offset in the masked or plain display text.
    pub fn display_caret(&self) -> usize {
        if self.options.sensitive {
            self.value()[..self.caret()].chars().count() * '•'.len_utf8()
        } else {
            self.caret()
        }
    }

    /// Reports whether the field is showing its placeholder.
    pub fn is_placeholder(&self) -> bool {
        self.value().is_empty() && !self.options.placeholder.is_empty()
    }

    /// Applies one edit command, enforcing the field policy.
    ///
    /// # Errors
    ///
    /// Rejects an edit that would exceed the length limit or insert a line
    /// break into a single-line field.
    pub fn apply(&mut self, edit: Edit) -> Result<(), FieldError> {
        let before = self.value().to_owned();
        self.editor.apply(edit)?;
        if let Err(error) = self.check(&before) {
            self.editor = Editor::new(Document::new(before));
            return Err(error);
        }
        self.revalidate();
        Ok(())
    }

    /// Pastes text at the selection.
    ///
    /// # Errors
    ///
    /// Rejects text that violates the field policy.
    pub fn paste(&mut self, text: &str) -> Result<(), FieldError> {
        let before = self.value().to_owned();
        self.editor.insert_str(text)?;
        if let Err(error) = self.check(&before) {
            self.editor = Editor::new(Document::new(before));
            return Err(error);
        }
        self.revalidate();
        Ok(())
    }

    /// Returns the selected text for a clipboard write.
    pub fn copy(&self) -> String {
        self.editor.document().selected_text().to_owned()
    }

    /// Cuts the selection, returning the removed text.
    pub fn cut(&mut self) -> String {
        let removed = self.copy();
        let _ = self.apply(Edit::Delete);
        removed
    }

    /// Replaces the whole value, as a controlled update would.
    pub fn set_value(&mut self, value: impl Into<String>) {
        let mut document = Document::new(value);
        // A controlled update keeps the caret usable: clamp it to the end.
        let end = document.text().len();
        let _ = document.move_caret(end);
        self.editor = Editor::new(document);
        self.revalidate();
    }

    /// Sets the validator's error text.
    pub fn set_error(&mut self, error: Option<String>) {
        self.error = error;
    }

    /// Re-runs intrinsic validation and returns the error, if any.
    pub fn revalidate(&mut self) -> Option<&str> {
        let value = self.value();
        let chars = value.chars().count();
        self.error = if self.options.max_chars.is_some_and(|max| chars > max) {
            Some("too long".to_owned())
        } else if !self.options.multiline && value.contains('\n') {
            Some("no line breaks".to_owned())
        } else {
            None
        };
        self.error.as_deref()
    }

    fn check(&self, _before: &str) -> Result<(), FieldError> {
        let value = self.value();
        if let Some(max) = self.options.max_chars
            && value.chars().count() > max
        {
            return Err(FieldError::TooLong);
        }
        if !self.options.multiline && value.contains('\n') {
            return Err(FieldError::NotMultiline);
        }
        Ok(())
    }
}
