//! Portable text editing: confirmed document, selection, history, and preedit.
//!
//! Offsets are byte offsets into the confirmed text and always land on a
//! UTF-8 boundary. A document carries its own revision, so a stale edit is
//! rejected instead of silently applying to a different value.

pub mod document;
pub mod edit;
pub mod field;
pub mod history;
pub mod preedit;

pub use document::{Document, DocumentError, Selection};
pub use edit::{Edit, EditError, Editor};
pub use field::{Field, FieldError, FieldOptions};
pub use history::History;
pub use preedit::{Preedit, PreeditError, PreeditSession};
