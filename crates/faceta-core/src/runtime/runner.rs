//! Single-writer command dispatch and coherent revision publication.

use std::{collections::VecDeque, num::NonZeroUsize, sync::Arc, time::Duration};

use crate::identity::next_runtime;
use crate::view::NodeSnapshot;

use super::{
    ActionRequest, Application, CancelReason, Command, CommandId, Commit, Completion, DriveError,
    Effect, Fault, Lifetime, MemoStore, OperationId, Outcome, Pending, Receipt, Rejection,
    Revision, Snapshot, StartError, Status, Step, SubmitError, TraceEvent, Update, ViewContext,
    ViewWork,
    queue::{Queue, Queued, Scheduled},
    registry::Registry,
};

/// One dequeued command resolved to what the application will handle.
enum Delivery<A: Application> {
    Message(A::Message),
    Effect {
        operation: OperationId,
        completion: Completion<A::Effect>,
    },
}

/// Bounded resources for one runtime instance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Maximum queued and temporarily reserved commands.
    pub commands: NonZeroUsize,
    /// Maximum trace events retained, with zero disabling retention.
    pub trace_events: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            commands: NonZeroUsize::MIN.saturating_add(63),
            trace_events: 256,
        }
    }
}

/// Owns application state and publishes immutable semantic revisions.
///
/// The host submits commands and drives turns on the same owner. Callback
/// continuations use `Update::defer` and cannot reenter the current turn.
pub struct Runtime<A: Application> {
    app: A,
    state: A::State,
    registry: Registry<A::Message>,
    /// Memoized view bodies, kept across turns so unchanged subtrees are reused.
    memos: MemoStore<A::Message>,
    work: ViewWork,
    queue: Queue<Command<A::Message, A::Effect>>,
    published: Arc<Snapshot>,
    status: Status,
    now: Duration,
    trace: VecDeque<TraceEvent>,
    trace_limit: usize,
    effects: std::collections::BTreeMap<OperationId, Pending<A::Effect>>,
    live: std::collections::BTreeMap<OperationId, Lifetime>,
    next_operation: u64,
    handed: std::collections::BTreeSet<OperationId>,
    scheduled: Vec<Scheduled<Command<A::Message, A::Effect>>>,
}

impl<A: Application> Runtime<A> {
    /// Mounts the application's initial controls at revision zero.
    ///
    /// # Errors
    ///
    /// Returns the mount failure if the initial view has invalid identity or
    /// the process cannot allocate another runtime identity.
    pub fn new(app: A, state: A::State, limits: Limits) -> Result<Self, StartError> {
        let runtime = next_runtime().ok_or(StartError::IdentityExhausted)?;
        let mut registry = Registry::new(runtime);
        let mut memos = MemoStore::new();
        let (roots, work) = {
            let mut context = ViewContext::new(&mut memos);
            let roots = app.compose(&state, &mut context);
            context.count_nodes(roots.len());
            (roots, context.finish())
        };
        let (nodes, _reconciled) = registry.reconcile(roots)?;
        Ok(Self {
            app,
            state,
            registry,
            memos,
            work,
            queue: Queue::new(runtime, limits.commands),
            published: Arc::new(Snapshot {
                revision: Revision {
                    runtime,
                    sequence: 0,
                },
                nodes,
            }),
            status: Status::Ready,
            now: Duration::ZERO,
            trace: VecDeque::new(),
            trace_limit: limits.trace_events,
            effects: std::collections::BTreeMap::new(),
            live: std::collections::BTreeMap::new(),
            next_operation: 0,
            handed: std::collections::BTreeSet::new(),
            scheduled: Vec::new(),
        })
    }

    /// Returns the last coherent snapshot, including after a fault or shutdown.
    pub fn snapshot(&self) -> Arc<Snapshot> {
        Arc::clone(&self.published)
    }

    /// Returns the current execution phase.
    pub fn status(&self) -> &Status {
        &self.status
    }

    /// Returns the work the most recent view evaluation did.
    ///
    /// Counts are body executions, not dirty flags: a memo reused without
    /// running its body increments `skipped`, never `evaluated`.
    pub fn view_work(&self) -> ViewWork {
        self.work
    }

    /// Iterates over the diagnostic events still retained, oldest first.
    pub fn trace(&self) -> impl ExactSizeIterator<Item = &TraceEvent> {
        self.trace.iter()
    }

    /// Reserves one command slot and returns its admission sequence.
    ///
    /// # Errors
    ///
    /// Returns a typed admission failure when the runtime is closed or at
    /// capacity. Action preconditions are checked later during dispatch.
    pub fn submit(
        &mut self,
        command: Command<A::Message, A::Effect>,
    ) -> Result<CommandId, SubmitError> {
        if self.status != Status::Ready {
            return Err(SubmitError::Closed(self.status.clone()));
        }
        let queued = self.queue.reserve(command, 0)?;
        Ok(self.admit(queued))
    }

    /// Closes admission and arranges to cancel the remaining queued commands.
    ///
    /// Continue stepping until idle to receive one cancellation receipt per
    /// queued command. A faulted runtime retains its original fault reason.
    pub fn stop(&mut self) {
        if self.status == Status::Ready {
            self.status = if self.queue.is_empty() {
                Status::Stopped
            } else {
                Status::Stopping
            };
        }
    }

    /// Dispatches one command at the supplied monotonic time.
    ///
    /// Returns `None` if there is no command to process. While stopping or
    /// faulted, stepping drains the queue with typed cancellation receipts.
    ///
    /// # Errors
    ///
    /// Returns a clock error before consuming work when the supplied time
    /// precedes an earlier turn, or a reentrancy error if a turn is active.
    pub fn step(&mut self, now: Duration) -> Result<Option<Step>, DriveError> {
        if now < self.now {
            return Err(DriveError::ClockReversed {
                previous: self.now,
                supplied: now,
            });
        }
        self.now = now;
        self.fire_due();

        Ok(match self.status {
            Status::Ready => self.queue.pop().map(|queued| {
                let id = queued.id;
                let (outcome, commit) = self.dispatch(queued);
                self.resolve(id, outcome, commit)
            }),
            Status::Stopping => self.cancel_pending(CancelReason::Shutdown),
            Status::Faulted(_) => self.cancel_pending(CancelReason::RuntimeFault),
            Status::Stopped => None,
            Status::Applying(command) => return Err(DriveError::Reentrant(command)),
        })
    }

    /// Moves scheduled messages whose deadline has passed into the queue.
    fn fire_due(&mut self) {
        let now = self.now;
        let mut waiting = Vec::new();
        for (at, queued) in std::mem::take(&mut self.scheduled) {
            if at <= now {
                self.queue.push(queued);
            } else {
                waiting.push((at, queued));
            }
        }
        self.scheduled = waiting;
    }

    /// Reports whether no queued or scheduled work remains.
    pub fn is_quiescent(&self) -> bool {
        self.queue.is_empty() && self.scheduled.is_empty()
    }

    /// Returns the next scheduled deadline, if any.
    pub fn next_deadline(&self) -> Option<Duration> {
        self.scheduled.first().map(|(at, _)| *at)
    }

    fn cancel_pending(&mut self, reason: CancelReason) -> Option<Step> {
        let queued = self.queue.pop();
        if reason == CancelReason::Shutdown && self.queue.is_empty() {
            self.status = Status::Stopped;
        }
        queued.map(|queued| self.resolve(queued.id, Outcome::Cancelled(reason), None))
    }

    fn resolve(&mut self, id: CommandId, outcome: Outcome, commit: Option<Commit>) -> Step {
        let revision = self.published.revision;
        self.record(TraceEvent::Resolved {
            command: id,
            revision,
        });
        Step {
            receipt: Receipt {
                command: id,
                revision,
                outcome,
            },
            commit,
        }
    }

    fn dispatch(
        &mut self,
        queued: Queued<Command<A::Message, A::Effect>>,
    ) -> (Outcome, Option<Commit>) {
        let id = queued.id;
        self.record(TraceEvent::Dispatched(id));
        self.status = Status::Applying(id);
        let message = match self.message(queued.command) {
            Ok(message) => message,
            Err(rejection) => {
                self.status = Status::Ready;
                return (Outcome::Rejected(rejection), None);
            }
        };
        let mut context: Update<'_, A::Message, A::Effect> = Update::new(self.now, &mut self.queue);
        match message {
            Delivery::Message(message) => self.app.update(&mut self.state, message, &mut context),
            Delivery::Effect {
                operation,
                completion,
            } => {
                if self.live.remove(&operation).is_some() {
                    self.effects.remove(&operation);
                    self.handed.remove(&operation);
                    self.app
                        .effect_completed(&mut self.state, operation, completion, &mut context);
                }
            }
        }
        let (deferred, scheduled, planned) = context.finish();
        let (roots, work) = {
            let mut context = ViewContext::new(&mut self.memos);
            let roots = self.app.compose(&self.state, &mut context);
            context.count_nodes(roots.len());
            (roots, context.finish())
        };
        self.work = work;
        self.record(TraceEvent::Evaluated { command: id, work });
        // Reused nodes keep the identity their path already had, so reconciliation
        // sees exactly what a full rebuild would have produced.
        let result = self
            .registry
            .reconcile(roots)
            .and_then(|(nodes, _reconciled)| self.publish(id, nodes));

        match result {
            Ok(commit) => {
                self.status = Status::Ready;
                for queued in deferred {
                    self.admit(queued);
                }
                self.scheduled.extend(scheduled);
                self.scheduled
                    .sort_by_key(|(at, queued)| (*at, queued.id.sequence));
                for pending in planned {
                    self.issue(pending);
                }
                let outcome = if commit.is_some() {
                    Outcome::Applied
                } else {
                    Outcome::NoChange
                };
                (outcome, commit)
            }
            Err(fault) => {
                self.status = Status::Faulted(fault.clone());
                (Outcome::Faulted(fault), None)
            }
        }
    }

    fn message(&self, command: Command<A::Message, A::Effect>) -> Result<Delivery<A>, Rejection> {
        match command {
            Command::Message(message) => Ok(Delivery::Message(message)),
            Command::Effect {
                operation,
                completion,
            } => Ok(Delivery::Effect {
                operation,
                completion,
            }),
            Command::Action(request) => self.action(request).map(Delivery::Message),
            Command::ActionWithMessage { request, message } => {
                self.action(request)?;
                Ok(Delivery::Message(message))
            }
        }
    }

    fn action(&self, request: ActionRequest) -> Result<A::Message, Rejection> {
        let actual = self.published.revision;
        if let Some(expected) = request.expected
            && expected != actual
        {
            return Err(Rejection::RevisionConflict { expected, actual });
        }
        self.registry.message(request)
    }

    fn publish(
        &mut self,
        command: CommandId,
        nodes: Vec<NodeSnapshot>,
    ) -> Result<Option<Commit>, Fault> {
        if nodes.len() == self.published.nodes.len()
            && nodes
                .iter()
                .zip(&self.published.nodes)
                .all(|(next, previous)| next.same_content(previous))
        {
            return Ok(None);
        }
        let base = self.published.revision;
        let sequence = base
            .sequence
            .checked_add(1)
            .ok_or(Fault::RevisionExhausted)?;
        let revision = Revision {
            runtime: base.runtime_id(),
            sequence,
        };
        let changes = super::diff(&self.published.nodes, &nodes);
        let patch = super::Patch::new(base, revision, changes);
        let snapshot = Arc::new(Snapshot { revision, nodes });
        self.published = Arc::clone(&snapshot);
        self.record(TraceEvent::Published {
            command,
            base,
            revision,
        });
        for node in snapshot.nodes() {
            let phases = node.dirty();
            if phases.any() {
                self.record(TraceEvent::Invalidated {
                    command,
                    node: node.id(),
                    phases,
                });
            }
        }
        Ok(Some(Commit {
            base,
            snapshot,
            patch,
        }))
    }

    /// Issues a planned effect after its turn committed.
    fn issue(&mut self, pending: Pending<A::Effect>) {
        let Some(sequence) = self.next_operation.checked_add(1) else {
            return;
        };
        self.next_operation = sequence;
        let operation = OperationId {
            runtime: self.published.revision.runtime_id(),
            sequence,
        };
        self.live.insert(operation, pending.lifetime);
        self.effects.insert(operation, pending);
    }

    /// Takes the effects the host should perform now.
    pub fn take_effects_range(&mut self) -> Vec<Effect<A::Effect>> {
        self.take_effects()
    }

    /// Returns an effect to the pending set when the host could not run it.
    pub fn restore_effect(&mut self, effect: Effect<A::Effect>) {
        self.handed.remove(&effect.operation);
        self.effects.insert(
            effect.operation,
            Pending {
                lifetime: effect.lifetime,
                request: effect.request,
            },
        );
    }

    /// Takes the effects the host should perform now.
    pub fn take_effects(&mut self) -> Vec<Effect<A::Effect>> {
        let stale: Vec<_> = self
            .effects
            .iter()
            .filter(|(_, pending)| self.stale(pending))
            .map(|(operation, _)| *operation)
            .collect();
        for operation in stale {
            self.effects.remove(&operation);
            self.live.remove(&operation);
            self.handed.remove(&operation);
        }
        let ready: Vec<_> = self
            .effects
            .keys()
            .filter(|operation| !self.handed.contains(operation))
            .copied()
            .collect();
        let mut effects = Vec::with_capacity(ready.len());
        for operation in ready {
            self.handed.insert(operation);
            if let Some(pending) = self.effects.remove(&operation) {
                effects.push(Effect {
                    operation,
                    lifetime: pending.lifetime,
                    request: pending.request,
                });
            }
        }
        effects
    }

    /// Delivers a completion from the host as a later command.
    ///
    /// # Errors
    ///
    /// Returns an admission error when the runtime is closed or full.
    pub fn complete(
        &mut self,
        operation: OperationId,
        completion: Completion<A::Effect>,
    ) -> Result<CommandId, SubmitError> {
        self.submit(Command::Effect {
            operation,
            completion,
        })
    }

    /// Cancels every effect whose owner is gone.
    pub fn cancel_stale(&mut self) {
        let stale: Vec<_> = self
            .effects
            .iter()
            .filter(|(_, effect)| self.stale(effect))
            .map(|(operation, _)| *operation)
            .collect();
        for operation in stale {
            self.effects.remove(&operation);
        }
    }

    fn stale(&self, effect: &Pending<A::Effect>) -> bool {
        match effect.lifetime {
            Lifetime::Application => false,
            Lifetime::Node(owner) => !self.registry.is_live(owner),
        }
    }

    fn admit(&mut self, queued: Queued<Command<A::Message, A::Effect>>) -> CommandId {
        let id = queued.id;
        self.queue.push(queued);
        self.record(TraceEvent::Admitted(id));
        id
    }

    fn record(&mut self, event: TraceEvent) {
        if self.trace_limit == 0 {
            return;
        }
        if self.trace.len() == self.trace_limit {
            self.trace.pop_front();
        }
        self.trace.push_back(event);
    }
}
