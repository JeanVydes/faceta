//! Managed effects: issue after commit, causal completion, cancellation, timers.

use std::{io, time::Duration};

use faceta::{
    core::{
        identity::NodeKey,
        runtime::{
            ActionRequest, Application, Command, Completion, Limits, OperationId, Outcome, Pending,
            Update,
        },
        view::{Action, Node, NodeKind, SemanticRole, Semantics},
    },
    headless::Headless,
};

use super::fixtures::TestResult;

const READ: SemanticRole = SemanticRole::new("fixture.effects", "read");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Effect {
    Clipboard,
}

#[derive(Clone, Copy, Debug)]
enum Message {
    Request,
    Tick,
}

#[derive(Default)]
struct State {
    requested: u32,
    completed: u32,
    ticks: u32,
}

struct Effects {
    trigger: NodeKey,
}

impl Effects {
    fn new() -> TestResult<Self> {
        Ok(Self {
            trigger: "trigger".parse()?,
        })
    }
}

impl Application for Effects {
    type State = State;
    type Message = Message;
    type Effect = Effect;

    fn view(&self, state: &State) -> Vec<Node<Message>> {
        vec![
            Node::new(self.trigger.clone())
                .kind(NodeKind::new("button"))
                .semantics(
                    Semantics::new(
                        READ,
                        format!(
                            "requested {} completed {} ticks {}",
                            state.requested, state.completed, state.ticks
                        ),
                    )
                    .bind(Action::Activate, || Message::Request),
                ),
        ]
    }

    fn update(
        &self,
        state: &mut State,
        message: Message,
        context: &mut Update<'_, Message, Effect>,
    ) {
        match message {
            Message::Request => {
                state.requested = state.requested.saturating_add(1);
                let _ = context.plan(Pending::application(Effect::Clipboard));
            }
            Message::Tick => {
                state.ticks = state.ticks.saturating_add(1);
                let _ = context.schedule(Duration::from_millis(10), Message::Tick);
            }
        }
    }

    fn effect_completed(
        &self,
        state: &mut State,
        _operation: OperationId,
        completion: Completion<Effect>,
        _: &mut Update<'_, Message, Effect>,
    ) {
        if let Completion::Finished(Effect::Clipboard) = completion {
            state.completed = state.completed.saturating_add(1);
        }
    }
}

fn host() -> TestResult<Headless<Effects>> {
    Ok(Headless::new(
        Effects::new()?,
        State::default(),
        Limits::default(),
    )?)
}

fn activate(host: &mut Headless<Effects>) -> TestResult {
    let snapshot = host.runtime().snapshot();
    let path = "/trigger".parse()?;
    let node = snapshot
        .find(&path)
        .ok_or_else(|| io::Error::other("missing trigger"))?;
    host.submit(Command::Action(ActionRequest::new(
        node.id(),
        Action::Activate,
    )))?;
    Ok(())
}

fn name(host: &Headless<Effects>) -> TestResult<String> {
    let path = "/trigger".parse()?;
    host.runtime()
        .snapshot()
        .find(&path)
        .and_then(|node| node.semantics())
        .map(|semantics| semantics.name().to_owned())
        .ok_or_else(|| io::Error::other("missing trigger name").into())
}

#[test]
fn effect_is_issued_only_after_the_turn_commits() -> TestResult {
    let mut host = host()?;
    host.respond_with(Completion::Finished(Effect::Clipboard));
    activate(&mut host)?;
    assert!(host.issued().is_empty(), "nothing issued before the turn");

    let step = host
        .step()?
        .ok_or_else(|| io::Error::other("missing turn"))?;
    assert_eq!(step.receipt.outcome, Outcome::Applied);
    assert_eq!(host.issued().len(), 1);
    Ok(())
}

#[test]
fn completion_reaches_the_application_with_its_operation_id() -> TestResult {
    let mut host = host()?;
    host.respond_with(Completion::Finished(Effect::Clipboard));
    activate(&mut host)?;
    host.step()?;
    assert_eq!(name(&host)?, "requested 1 completed 0 ticks 0");

    host.step()?;
    assert_eq!(name(&host)?, "requested 1 completed 1 ticks 0");
    Ok(())
}

#[test]
fn a_failed_effect_does_not_count_as_completed() -> TestResult {
    let mut host = host()?;
    host.respond_with(Completion::Failed("no clipboard".to_owned()));
    activate(&mut host)?;
    host.step()?;
    host.step()?;
    assert_eq!(name(&host)?, "requested 1 completed 0 ticks 0");
    Ok(())
}

#[test]
fn unknown_completion_is_discarded() -> TestResult {
    let mut host = host()?;
    host.respond_with(Completion::Finished(Effect::Clipboard));
    activate(&mut host)?;
    // The first turn issues the effect; the host delivers its queued result
    // on the following turn.
    host.step()?;
    host.step()?;
    let operation = host
        .issued()
        .first()
        .copied()
        .ok_or_else(|| io::Error::other("missing operation"))?;

    // A completion the runtime never issued is ignored, not delivered.
    let unknown = OperationId::for_test(operation.runtime_id(), u64::MAX);
    host.runtime_mut()
        .complete(unknown, Completion::Finished(Effect::Clipboard))?;
    assert_eq!(name(&host)?, "requested 1 completed 1 ticks 0");
    Ok(())
}

#[test]
fn scheduled_message_runs_when_its_deadline_arrives() -> TestResult {
    let mut host = host()?;
    host.submit(Command::Message(Message::Tick))?;
    host.step()?;
    assert_eq!(host.now(), Duration::ZERO);
    let turns = host.run_until_quiescent(2)?;
    assert_eq!(turns, 2);
    assert_eq!(host.now(), Duration::from_millis(20));
    assert_eq!(name(&host)?, "requested 0 completed 0 ticks 3");
    Ok(())
}

#[test]
fn quiescence_reports_pending_scheduled_work() -> TestResult {
    let mut host = host()?;
    host.submit(Command::Message(Message::Tick))?;
    assert!(!host.runtime().is_quiescent());
    host.step()?;
    assert_eq!(
        host.runtime().next_deadline(),
        Some(Duration::from_millis(10))
    );
    Ok(())
}
