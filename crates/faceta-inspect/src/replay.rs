//! Deterministic replay of a recorded command sequence.
//!
//! A recording stores the commands, the virtual clock steps, and the host
//! effect results. Replaying it through the same runtime must reproduce the
//! same revisions and receipts. An incomplete recording reports itself as
//! incomplete instead of silently diverging.

use std::time::Duration;

use faceta_core::runtime::{Application, Command, CommandId, Limits, Receipt, Revision, Runtime};

/// One recorded turn: a command and the virtual time it ran at.
#[derive(Clone, Debug)]
pub struct RecordedCommand<M, E = ()>
where
    M: Clone + std::fmt::Debug,
{
    /// Command that was admitted.
    pub command: Command<M, E>,
    /// Virtual time supplied to the turn, in milliseconds.
    pub at_millis: u64,
    /// Receipt observed when the recording was made.
    pub receipt: Option<Receipt>,
}

/// A replayable sequence of commands for one application.
#[derive(Clone, Debug)]
pub struct Recording<M, E = ()>
where
    M: Clone + std::fmt::Debug,
{
    commands: Vec<RecordedCommand<M, E>>,
    limits: Limits,
    complete: bool,
}

impl<M: Clone + std::fmt::Debug, E> Recording<M, E> {
    /// Starts an empty recording with the runtime limits it was made under.
    pub fn new(limits: Limits) -> Self {
        Self {
            commands: Vec::new(),
            limits,
            complete: true,
        }
    }

    /// Appends one turn to the recording.
    pub fn push(&mut self, command: Command<M, E>, at_millis: u64, receipt: Option<Receipt>) {
        if receipt.is_none() {
            self.complete = false;
        }
        self.commands.push(RecordedCommand {
            command,
            at_millis,
            receipt,
        });
    }

    /// Marks the recording as truncated, for example after a crash.
    pub fn mark_incomplete(&mut self) {
        self.complete = false;
    }

    /// Reports whether every turn recorded its receipt.
    pub fn is_complete(&self) -> bool {
        self.complete
    }

    /// Returns the recorded turns in order.
    pub fn commands(&self) -> &[RecordedCommand<M, E>] {
        &self.commands
    }

    /// Returns the limits the recording was made under.
    pub fn limits(&self) -> Limits {
        self.limits
    }
}

/// The observed result of replaying one turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplayedTurn {
    /// Admission sequence assigned during replay.
    pub command: CommandId,
    /// Outcome observed during replay.
    pub outcome: faceta_core::runtime::Outcome,
    /// Revision after the turn.
    pub revision: Revision,
    /// Whether the replayed receipt matched the recording.
    pub matched: bool,
}

/// A replay diverged from its recording.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ReplayError {
    /// The recording is missing receipts and cannot prove equality.
    #[error("the recording is incomplete")]
    Incomplete,
    /// The replayed turn produced a different receipt.
    #[error("turn {index} diverged: expected {expected:?}, got {actual:?}")]
    Diverged {
        /// Zero-based turn index.
        index: usize,
        /// Receipt recorded originally.
        expected: Box<Receipt>,
        /// Receipt observed during replay.
        actual: Box<Receipt>,
    },
    /// The virtual clock went backwards in the recording.
    #[error("turn {index} moves the clock backwards")]
    ClockReversed {
        /// Zero-based turn index.
        index: usize,
    },
    /// The runtime could not be mounted or driven during replay.
    #[error("replay could not run: {0}")]
    Start(String),
}

/// A recording replayed through the real runtime.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replay {
    /// One entry per recorded turn.
    pub turns: Vec<ReplayedTurn>,
    /// Final revision after every turn.
    pub revision: Revision,
}

/// Compares two receipts by their logical result.
///
/// Command and revision identifiers are scoped to a runtime, and a replay
/// mounts a new one. Their sequences, the outcome, and the revision sequence
/// are what must agree.
fn logically_equal(expected: &Receipt, actual: &Receipt) -> bool {
    expected.command.sequence() == actual.command.sequence()
        && expected.revision.sequence() == actual.revision.sequence()
        && expected.outcome == actual.outcome
}

/// Re-runs a recording against a freshly mounted runtime.
///
/// The application is rebuilt from scratch and every recorded command is
/// submitted at its recorded virtual time. A receipt mismatch stops the
/// replay with [`ReplayError::Diverged`].
///
/// # Errors
///
/// Returns [`ReplayError::Incomplete`] when the recording has no receipt for a
/// turn, and [`ReplayError::Diverged`] when a replayed receipt differs.
pub fn replay<A: Application>(
    app: A,
    state: A::State,
    recording: &Recording<A::Message, A::Effect>,
) -> Result<Replay, ReplayError>
where
    A::Message: Clone + std::fmt::Debug,
    A::Effect: Clone + std::fmt::Debug,
{
    if !recording.is_complete() {
        return Err(ReplayError::Incomplete);
    }
    let mut runtime = Runtime::new(app, state, recording.limits())
        .map_err(|error| ReplayError::Start(error.to_string()))?;
    let mut turns = Vec::new();
    let mut previous = 0;
    for (index, recorded) in recording.commands().iter().enumerate() {
        if recorded.at_millis < previous {
            return Err(ReplayError::ClockReversed { index });
        }
        previous = recorded.at_millis;
        runtime
            .submit(recorded.command.clone())
            .map_err(|error| ReplayError::Start(error.to_string()))?;
        let step = runtime
            .step(Duration::from_millis(recorded.at_millis))
            .map_err(|error| ReplayError::Start(error.to_string()))?
            .ok_or(ReplayError::Incomplete)?;
        let matched = recorded
            .receipt
            .as_ref()
            .is_some_and(|expected| logically_equal(expected, &step.receipt));
        if let (false, Some(expected)) = (matched, recorded.receipt.as_ref()) {
            return Err(ReplayError::Diverged {
                index,
                expected: Box::new(expected.clone()),
                actual: Box::new(step.receipt.clone()),
            });
        }
        turns.push(ReplayedTurn {
            command: step.receipt.command,
            outcome: step.receipt.outcome.clone(),
            revision: step.receipt.revision,
            matched,
        });
    }
    Ok(Replay {
        revision: runtime.snapshot().revision(),
        turns,
    })
}
