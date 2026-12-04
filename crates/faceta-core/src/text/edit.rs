//! Editing commands applied to a confirmed document.

use super::{Document, DocumentError, History};

/// A portable edit command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Edit {
    /// Insert text at the caret, replacing the selection.
    Insert(char),
    /// Delete the selection, or the character before the caret.
    Backspace,
    /// Delete the selection, or the character after the caret.
    Delete,
    /// Move the caret one character to the left.
    Left,
    /// Move the caret one character to the right.
    Right,
    /// Move the caret to the start of the document.
    Home,
    /// Move the caret to the end of the document.
    End,
    /// Undo the last accepted edit.
    Undo,
    /// Redo the last undone edit.
    Redo,
}

/// A document plus its undo history.
#[derive(Clone, Debug)]
pub struct Editor {
    document: Document,
    history: History,
    read_only: bool,
}

impl Editor {
    /// Creates an editor over a confirmed document.
    pub fn new(document: Document) -> Self {
        let history = History::new(document.clone());
        Self {
            document,
            history,
            read_only: false,
        }
    }

    /// Returns the confirmed document.
    pub fn document(&self) -> &Document {
        &self.document
    }

    /// Rejects every mutating edit while set.
    pub fn set_read_only(&mut self, read_only: bool) {
        self.read_only = read_only;
    }

    /// Applies one edit command.
    ///
    /// # Errors
    ///
    /// Rejects edits on a read-only editor and offsets that would split a
    /// character.
    pub fn apply(&mut self, edit: Edit) -> Result<(), EditError> {
        match edit {
            Edit::Undo => return self.undo(),
            Edit::Redo => return self.redo(),
            Edit::Left | Edit::Right | Edit::Home | Edit::End => {
                return self.navigate(edit);
            }
            _ => {}
        }
        if self.read_only {
            return Err(EditError::ReadOnly);
        }
        match edit {
            Edit::Insert(ch) => {
                let range = self.document.range();
                let mut buffer = [0; 4];
                self.document.apply(range, ch.encode_utf8(&mut buffer));
            }
            Edit::Backspace => {
                let range = self.deletion_range(true)?;
                self.document.apply(range, "");
            }
            Edit::Delete => {
                let range = self.deletion_range(false)?;
                self.document.apply(range, "");
            }
            Edit::Undo | Edit::Redo | Edit::Left | Edit::Right | Edit::Home | Edit::End => {}
        }
        self.history.record(self.document.clone());
        Ok(())
    }

    /// Inserts a whole string, such as a paste, replacing the selection.
    ///
    /// # Errors
    ///
    /// Rejects pastes on a read-only editor.
    pub fn insert_str(&mut self, text: &str) -> Result<(), EditError> {
        if self.read_only {
            return Err(EditError::ReadOnly);
        }
        let range = self.document.range();
        self.document.apply(range, text);
        self.history.record(self.document.clone());
        Ok(())
    }

    fn navigate(&mut self, edit: Edit) -> Result<(), EditError> {
        let text = self.document.text();
        let caret = self.document.selection().focus();
        let offset = match edit {
            Edit::Left => text[..caret]
                .char_indices()
                .next_back()
                .map_or(0, |(index, _)| index),
            Edit::Right => text[caret..]
                .char_indices()
                .nth(1)
                .map_or(text.len(), |(index, _)| caret + index),
            Edit::Home => 0,
            Edit::End => text.len(),
            _ => caret,
        };
        self.document
            .move_caret(offset)
            .map_err(EditError::Document)
    }

    fn deletion_range(&self, backward: bool) -> Result<std::ops::Range<usize>, EditError> {
        let selection = self.document.range();
        if !selection.is_empty() {
            return Ok(selection);
        }
        let text = self.document.text();
        let caret = self.document.selection().focus();
        let range = if backward {
            let start = text[..caret]
                .char_indices()
                .next_back()
                .map_or(0, |(index, _)| index);
            start..caret
        } else {
            let end = text[caret..]
                .char_indices()
                .nth(1)
                .map_or(text.len(), |(index, _)| caret + index);
            caret..end
        };
        Document::validate(text, &range).map_err(EditError::Document)?;
        Ok(range)
    }

    fn undo(&mut self) -> Result<(), EditError> {
        let previous = self.history.undo().ok_or(EditError::NothingToUndo)?;
        self.document = previous;
        Ok(())
    }

    fn redo(&mut self) -> Result<(), EditError> {
        let next = self.history.redo().ok_or(EditError::NothingToRedo)?;
        self.document = next;
        Ok(())
    }
}

/// An edit could not be applied.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum EditError {
    /// The editor is read-only.
    #[error("the editor is read-only")]
    ReadOnly,
    /// The document rejected the offset or range.
    #[error(transparent)]
    Document(#[from] DocumentError),
    /// The history has no earlier state.
    #[error("nothing to undo")]
    NothingToUndo,
    /// The history has no later state.
    #[error("nothing to redo")]
    NothingToRedo,
}
