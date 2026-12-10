//! Application model, typed controls, and work deferred by a running turn.

use std::time::Duration;

use crate::view::Node;

use super::queue::{Queue, Queued, Scheduled};

/// The work one turn produced: immediate messages, scheduled messages, effects.
pub(super) type Finished<M, E> = (
    Vec<Queued<Command<M, E>>>,
    Vec<Scheduled<Command<M, E>>>,
    Vec<super::Pending<E>>,
);
use super::{Command, CommandId, Completion, OperationId, SubmitError, ViewContext};

/// A portable application with an explicit model and command vocabulary.
pub trait Application {
    /// Mutable model held by one runtime.
    type State;
    /// Typed messages produced by controls and managed host work.
    type Message;
    /// Host work an update can plan, such as a clipboard read.
    type Effect;

    /// Describes the current roots in declaration order.
    ///
    /// This projection is read-only with respect to application state. Keys are
    /// unique among siblings, and may repeat under distinct parents.
    fn view(&self, state: &Self::State) -> Vec<Node<Self::Message>>;

    /// Describes the current roots with dependency tracking.
    ///
    /// The runtime calls this once per turn instead of [`Application::view`].
    /// `watch` declares the state projections a body reads and `memo` reuses a
    /// subtree whose projections are unchanged. The default forwards to
    /// `view`, so an application that does not track dependencies keeps its
    /// exact behavior; overriding this method is what opts into memoization.
    fn compose(
        &self,
        state: &Self::State,
        context: &mut ViewContext<'_, Self::Message>,
    ) -> Vec<Node<Self::Message>> {
        let _ = context;
        self.view(state)
    }

    /// Applies one message to application state.
    ///
    /// Validate fallible app operations before modifying the model. This
    /// callback has no implicit rollback. Use the context to schedule later work.
    fn update(
        &self,
        state: &mut Self::State,
        message: Self::Message,
        context: &mut Update<'_, Self::Message, Self::Effect>,
    );

    /// Handles the terminal result of a managed effect.
    ///
    /// The default ignores completions, which is right for applications that
    /// plan no effects. A stale completion is never delivered here.
    fn effect_completed(
        &self,
        _state: &mut Self::State,
        _operation: OperationId,
        _completion: Completion<Self::Effect>,
        _context: &mut Update<'_, Self::Message, Self::Effect>,
    ) {
    }
}

/// Time and deferred work available to a running command.
pub struct Update<'a, M, E = ()> {
    now: Duration,
    queue: &'a mut Queue<Command<M, E>>,
    deferred: Vec<Queued<Command<M, E>>>,
    scheduled: Vec<Scheduled<Command<M, E>>>,
    effects: Vec<super::Pending<E>>,
}

impl<'a, M, E> Update<'a, M, E> {
    pub(super) fn new(now: Duration, queue: &'a mut Queue<Command<M, E>>) -> Self {
        Self {
            now,
            queue,
            deferred: Vec::new(),
            scheduled: Vec::new(),
            effects: Vec::new(),
        }
    }

    /// Reserves a message to run on a later turn, no earlier than `after`.
    ///
    /// The slot is reserved now, so the queue stays bounded, but the runtime
    /// only makes it available once its deadline is reached. Deadlines use the
    /// host's clock, which is virtual in the headless host.
    ///
    /// # Errors
    ///
    /// Returns `SubmitError::Full` when the queue has no space including
    /// current reservations, or `SubmitError::SequenceExhausted` on ID exhaustion.
    pub fn schedule(&mut self, after: Duration, message: M) -> Result<CommandId, SubmitError> {
        let staged = self.deferred.len().saturating_add(self.scheduled.len());
        let queued = self.queue.reserve(Command::Message(message), staged)?;
        let id = queued.id;
        let at = self.now.saturating_add(after);
        self.scheduled.push((at, queued));
        Ok(id)
    }

    /// Plans host work to issue after this turn commits.
    ///
    /// # Errors
    ///
    /// Returns `SubmitError::Full` when the effect queue is at capacity.
    pub fn plan(&mut self, effect: super::Pending<E>) -> Result<(), SubmitError> {
        if self.effects.len() >= self.queue.capacity() {
            return Err(SubmitError::Full);
        }
        self.effects.push(effect);
        Ok(())
    }

    /// Returns the monotonic time provided by the host for this turn.
    pub fn now(&self) -> Duration {
        self.now
    }

    /// Reserves a FIFO slot for a message to run on a later turn.
    ///
    /// The reservation is published after successful projection of the
    /// current turn. If the current turn faults, the reservation is discarded.
    ///
    /// # Errors
    ///
    /// Returns `SubmitError::Full` when the queue has no space including
    /// current reservations, or `SubmitError::SequenceExhausted` on ID exhaustion.
    pub fn defer(&mut self, message: M) -> Result<CommandId, SubmitError> {
        let queued = self
            .queue
            .reserve(Command::Message(message), self.deferred.len())?;
        let id = queued.id;
        self.deferred.push(queued);
        Ok(id)
    }
}

impl<'a, M, E> Update<'a, M, E> {
    /// Splits the context into deferred commands and planned effects.
    pub(super) fn finish(self) -> Finished<M, E> {
        (self.deferred, self.scheduled, self.effects)
    }
}
