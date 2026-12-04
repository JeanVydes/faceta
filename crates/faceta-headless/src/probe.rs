//! A semantic projection consumer with explicit revision recovery.

use std::sync::Arc;

use faceta_core::runtime::{Commit, PatchError, Patched, Revision, Snapshot};

/// Test consumer of published semantic revisions.
///
/// The probe observes control snapshots. It does not claim native geometry or
/// visual presentation.
pub struct Probe {
    applied: Arc<Snapshot>,
}

impl Probe {
    /// Starts at an existing coherent baseline.
    pub fn new(baseline: Arc<Snapshot>) -> Self {
        Self { applied: baseline }
    }

    /// Returns the current applied projection.
    pub fn snapshot(&self) -> &Snapshot {
        &self.applied
    }

    /// Applies a commit based on the probe's current revision.
    ///
    /// # Errors
    ///
    /// Returns a typed error for foreign runtime observations or a missing
    /// base, keeping the current projection available.
    pub fn apply(&mut self, commit: &Commit) -> Result<(), ProbeError> {
        self.verify_runtime(commit.snapshot())?;
        let applied = self.applied.revision();
        if commit.base() != applied {
            return Err(ProbeError::MissingBase {
                expected: applied,
                received: commit.base(),
            });
        }
        // The presenter advances only by consuming the patch, so a bad patch
        // is caught instead of silently accepting a newer snapshot.
        let mut patched = Patched::new(applied, self.applied.nodes().to_vec());
        match patched.apply(commit.patch()) {
            Ok(()) => {}
            Err(PatchError::WrongBase { .. }) => {
                return Err(ProbeError::MissingBase {
                    expected: applied,
                    received: commit.base(),
                });
            }
            Err(_) => return Err(ProbeError::InvalidPatch),
        }
        // The patched projection must equal the published one, not merely
        // resemble it: this is the reference-rebuild oracle.
        let matches = patched.nodes().len() == commit.snapshot().nodes().len()
            && patched
                .nodes()
                .iter()
                .zip(commit.snapshot().nodes())
                .all(|(patched, published)| patched.same_content(published));
        if !matches {
            return Err(ProbeError::InvalidPatch);
        }
        self.applied = Arc::clone(commit.snapshot());
        Ok(())
    }

    /// Recovers after a revision gap using a complete snapshot.
    ///
    /// # Errors
    ///
    /// A snapshot from a different runtime or an older revision is rejected.
    pub fn resync(&mut self, checkpoint: Arc<Snapshot>) -> Result<(), ProbeError> {
        self.verify_runtime(&checkpoint)?;
        if checkpoint.revision().sequence() < self.applied.revision().sequence() {
            return Err(ProbeError::OlderSnapshot);
        }
        self.applied = checkpoint;
        Ok(())
    }

    fn verify_runtime(&self, snapshot: &Snapshot) -> Result<(), ProbeError> {
        if self.applied.runtime_id() == snapshot.runtime_id() {
            Ok(())
        } else {
            Err(ProbeError::ForeignRuntime)
        }
    }
}

/// A probe could not advance its current projection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ProbeError {
    /// A commit or snapshot belongs to a different runtime.
    #[error("observation belongs to a different runtime")]
    ForeignRuntime,
    /// The probe missed a revision and needs an appropriate new baseline.
    #[error("expected base {expected:?}, received {received:?}")]
    MissingBase {
        /// The probe's current applied revision.
        expected: Revision,
        /// The base required by the incoming commit.
        received: Revision,
    },
    /// The proposed baseline predates the applied revision.
    #[error("snapshot predates the applied projection")]
    OlderSnapshot,
    /// The patch did not reconstruct the published projection.
    #[error("patch did not reproduce the published projection")]
    InvalidPatch,
}
