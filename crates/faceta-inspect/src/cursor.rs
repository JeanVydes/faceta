//! Versioned, resumable cursors over a runtime's revision stream.

use faceta_core::runtime::Revision;

/// A resumable position in one runtime's revision stream.
///
/// A cursor names the last revision a consumer applied. Resuming from it is
/// only valid while the runtime still recognizes that revision; otherwise the
/// consumer must resynchronize from a snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Cursor {
    revision: Revision,
    oldest: Option<Revision>,
}

impl Cursor {
    /// Creates a cursor at a revision the consumer already applied.
    pub const fn at(revision: Revision) -> Self {
        Self {
            revision,
            oldest: None,
        }
    }

    /// Records the oldest revision the runtime can still replay from.
    ///
    /// A cursor older than that range expires and must resynchronize.
    pub const fn with_oldest(mut self, oldest: Revision) -> Self {
        self.oldest = Some(oldest);
        self
    }

    /// Reports whether the runtime can still replay from this cursor.
    pub fn is_expired(self) -> bool {
        self.oldest
            .is_some_and(|oldest| self.revision.sequence() < oldest.sequence())
    }

    /// Returns the revision this cursor points at.
    pub const fn revision(self) -> Revision {
        self.revision
    }

    /// Reports whether a later revision continues this cursor directly.
    pub fn continues(self, next: Revision) -> bool {
        self.revision.runtime_id() == next.runtime_id()
            && next.sequence() == self.revision.sequence().saturating_add(1)
    }
}

/// The outcome of resuming a subscription from a cursor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Resume {
    /// The cursor is current and no revision was missed.
    Current,
    /// The cursor is behind; the consumer should apply this next revision.
    Next(Revision),
    /// The cursor is no longer valid and the consumer needs a snapshot.
    Resync {
        /// Revision the consumer may resynchronize to.
        available: Revision,
    },
}

/// Evaluates a cursor against the runtime's latest revision.
pub fn resume(cursor: Cursor, latest: Revision) -> Resume {
    let current = cursor.revision();
    if cursor.is_expired() {
        return Resume::Resync { available: latest };
    }
    if current.runtime_id() != latest.runtime_id() {
        return Resume::Resync { available: latest };
    }
    if current.sequence() == latest.sequence() {
        Resume::Current
    } else if cursor.continues(latest) {
        Resume::Next(latest)
    } else if current.sequence() < latest.sequence() {
        // A gap: the consumer missed revisions it can no longer replay.
        Resume::Resync { available: latest }
    } else {
        // The cursor is from the future relative to the runtime.
        Resume::Resync { available: latest }
    }
}
