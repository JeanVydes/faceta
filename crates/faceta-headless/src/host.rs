//! Drives the portable runtime with virtual monotonic time.
//!
//! The host owns the clock and the results of managed effects. Nothing here
//! touches real time or a platform service: a test decides when time moves and
//! what every effect returns.

use std::{collections::VecDeque, time::Duration};

use faceta_core::runtime::{
    Application, Command, CommandId, Completion, DriveError, Effect, Limits, OperationId, Runtime,
    StartError, Step, SubmitError,
};

/// Host for the real runtime with caller-controlled monotonic time.
pub struct Headless<A: Application> {
    runtime: Runtime<A>,
    now: Duration,
    results: VecDeque<Completion<A::Effect>>,
    issued: Vec<OperationId>,
}

impl<A: Application> Headless<A> {
    /// Mounts the application at virtual time zero.
    ///
    /// # Errors
    ///
    /// Returns the underlying runtime mount failure.
    pub fn new(app: A, state: A::State, limits: Limits) -> Result<Self, StartError> {
        Ok(Self {
            runtime: Runtime::new(app, state, limits)?,
            now: Duration::ZERO,
            results: VecDeque::new(),
            issued: Vec::new(),
        })
    }

    /// Returns the runtime for status, snapshot and trace queries.
    pub fn runtime(&self) -> &Runtime<A> {
        &self.runtime
    }

    /// Returns the mutable runtime for effect queries and completions.
    pub fn runtime_mut(&mut self) -> &mut Runtime<A> {
        &mut self.runtime
    }

    /// Enqueues a message or semantic action without executing it.
    ///
    /// # Errors
    ///
    /// The runtime may reject admission before enqueueing work.
    pub fn submit(
        &mut self,
        command: Command<A::Message, A::Effect>,
    ) -> Result<CommandId, SubmitError> {
        self.runtime.submit(command)
    }

    /// Queues the result the next issued effect will produce.
    pub fn respond_with(&mut self, result: Completion<A::Effect>) {
        self.results.push_back(result);
    }

    /// Returns the operations issued so far, in issue order.
    pub fn issued(&self) -> &[OperationId] {
        &self.issued
    }

    /// Runs one turn at the current virtual time.
    ///
    /// After a successful turn the host performs the issued effects by
    /// delivering their queued results as later commands.
    ///
    /// # Errors
    ///
    /// Propagates any clock rejection from the runtime.
    pub fn step(&mut self) -> Result<Option<Step>, DriveError> {
        let step = self.runtime.step(self.now)?;
        if step.is_some() {
            self.perform_effects()?;
        }
        Ok(step)
    }

    /// Runs scheduled work until nothing remains or `limit` turns pass.
    ///
    /// Returns the number of turns that ran. Time advances to the next
    /// deadline only when no immediate work is left.
    ///
    /// # Errors
    ///
    /// Propagates a clock rejection from the runtime.
    pub fn run_until_quiescent(&mut self, limit: usize) -> Result<usize, DriveError> {
        let mut turns = 0;
        while turns < limit {
            if self.runtime.next_deadline().is_some_and(|at| at > self.now) {
                let at = self.runtime.next_deadline().unwrap_or(self.now);
                self.now = at;
            }
            if self.step()?.is_none() {
                break;
            }
            turns += 1;
        }
        Ok(turns)
    }

    fn perform_effects(&mut self) -> Result<(), DriveError> {
        for effect in self.runtime.take_effects() {
            self.issued.push(effect.operation);
            let result = self
                .results
                .pop_front()
                .unwrap_or(Completion::Failed("no queued result".to_owned()));
            // Admission can legitimately fail when the queue is full; the
            // effect result is then lost and the caller sees it as pending.
            if self.runtime.complete(effect.operation, result).is_ok() {
                continue;
            }
        }
        Ok(())
    }

    /// Returns the current virtual time.
    pub fn now(&self) -> Duration {
        self.now
    }

    /// Advances the clock without implicitly dispatching any work.
    ///
    /// # Errors
    ///
    /// Returns an overflow error and preserves the current time if the new
    /// timestamp cannot be represented.
    pub fn advance_by(&mut self, delta: Duration) -> Result<Duration, ClockOverflow> {
        self.now = self.now.checked_add(delta).ok_or(ClockOverflow)?;
        Ok(self.now)
    }

    /// Closes admission. Call `step` to collect any cancellation receipts.
    pub fn stop(&mut self) {
        self.runtime.stop();
    }
}

impl<A: Application> Headless<A>
where
    A::Effect: Clone,
{
    /// Returns the effects a host still owes a result for.
    pub fn outstanding(&mut self) -> Vec<Effect<A::Effect>> {
        self.runtime.take_effects()
    }
}

/// The requested time exceeded the virtual clock's range.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("virtual clock overflow")]
pub struct ClockOverflow;
