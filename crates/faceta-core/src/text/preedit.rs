//! Input-method composition kept separate from confirmed text.
//!
//! A preedit session carries its own buffer and the original range it will
//! replace. The confirmed document never changes until the session commits.

use std::ops::Range;

use super::Document;

/// An active composition session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreeditSession {
    id: u64,
    original: Range<usize>,
    buffer: String,
}

/// The composed (uncommitted) text of one session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preedit {
    session: PreeditSession,
}

impl Preedit {
    /// Starts a composition over the current selection.
    pub fn start(document: &Document, id: u64) -> Self {
        Self {
            session: PreeditSession {
                id,
                original: document.range(),
                buffer: String::new(),
            },
        }
    }

    /// Returns the session identity.
    pub const fn id(&self) -> u64 {
        self.session.id
    }

    /// Returns the range the composition will replace on commit.
    pub fn original(&self) -> Range<usize> {
        self.session.original.clone()
    }

    /// Returns the uncommitted buffer.
    pub fn buffer(&self) -> &str {
        &self.session.buffer
    }

    /// Replaces the uncommitted buffer.
    pub fn update(&mut self, buffer: impl Into<String>) {
        self.session.buffer = buffer.into();
    }

    /// Commits the buffer into the document.
    ///
    /// # Errors
    ///
    /// Rejects a session whose original range no longer fits the document,
    /// which happens after an external replacement or a stale session.
    pub fn commit(mut self, document: &mut Document) -> Result<(), PreeditError> {
        Document::validate(document.text(), &self.session.original)
            .map_err(|_| PreeditError::StaleRange)?;
        let buffer = std::mem::take(&mut self.session.buffer);
        document.apply(self.session.original.clone(), &buffer);
        Ok(())
    }

    /// Cancels the composition, leaving the confirmed document unchanged.
    pub fn cancel(self) {}
}

/// A composition could not be committed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum PreeditError {
    /// The original range no longer matches the confirmed document.
    #[error("the composition range is stale")]
    StaleRange,
}
