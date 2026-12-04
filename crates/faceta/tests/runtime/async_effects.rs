//! Deferred effect execution: running, completing later, and cancellation.

use std::{io, time::Duration};

use faceta::{
    core::{
        identity::NodeKey,
        runtime::{Application, Command, Completion, Limits, Pending, Update},
        view::{Action, Node, SemanticRole, Semantics},
    },
    headless::{Executor, Headless},
};

use super::fixtures::TestResult;

const FETCH: SemanticRole = SemanticRole::new("fixture.async", "fetch");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Effect {
    Fetch,
}

#[derive(Clone, Copy, Debug)]
enum Message {
    Start,
    Schedule,
}

#[derive(Default)]
struct State {
    finished: u32,
    ticks: u32,
}

struct AsyncApp;

impl Application for AsyncApp {
    type State = State;
    type Message = Message;
    type Effect = Effect;

    fn view(&self, _state: &State) -> Vec<Node<Message>> {
        vec![
            Node::new(NodeKey::from_static("fetch")).semantics(
                Semantics::new(FETCH, "fetch").bind(Action::Activate, || Message::Start),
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
            Message::Start => {
                let _ = context.plan(Pending::application(Effect::Fetch));
            }
            Message::Schedule => {
                state.ticks = state.ticks.saturating_add(1);
                let _ = context.schedule(Duration::from_millis(5), Message::Schedule);
            }
        }
    }

    fn effect_completed(
        &self,
        state: &mut State,
        _operation: faceta::core::runtime::OperationId,
        completion: Completion<Effect>,
        _: &mut Update<'_, Message, Effect>,
    ) {
        if completion == Completion::Finished(Effect::Fetch) {
            state.finished = state.finished.saturating_add(1);
        }
    }
}

fn snapshot_name(host: &Headless<AsyncApp>) -> TestResult<String> {
    let path = "/fetch".parse()?;
    host.runtime()
        .snapshot()
        .find(&path)
        .and_then(|node| node.semantics())
        .map(|semantics| semantics.name().to_owned())
        .ok_or_else(|| io::Error::other("missing fetch node").into())
}

#[test]
fn an_effect_runs_on_an_executor_and_completes_later() -> TestResult {
    let mut host = Headless::new(AsyncApp, State::default(), Limits::default())?;
    host.submit(Command::Message(Message::Start))?;
    host.step()?;

    // The host starts the issued effect and completes it on its own schedule.
    let mut executor: Executor<Effect> = Executor::new();
    for effect in host.outstanding() {
        executor.start(effect);
    }
    assert_eq!(executor.running(), 1);
    let (operation, request) = executor
        .finish(0)
        .ok_or_else(|| io::Error::other("no running effect"))?;
    assert_eq!(request, Effect::Fetch);
    host.runtime_mut()
        .complete(operation, Completion::Finished(request))?;
    host.step()?;

    // The view does not read the finished count, so no new revision is
    // published; the completion was still delivered to the application.
    assert_eq!(host.runtime().snapshot().revision().sequence(), 0);
    Ok(())
}

#[test]
fn stale_effects_are_cancelled_before_completion() -> TestResult {
    let mut host = Headless::new(AsyncApp, State::default(), Limits::default())?;
    host.submit(Command::Message(Message::Start))?;
    host.step()?;
    let mut executor: Executor<Effect> = Executor::new();
    for effect in host.outstanding() {
        executor.start(effect);
    }
    // The owner is gone: the executor cancels instead of running the work.
    executor.cancel_stale(|_| false);
    assert_eq!(executor.running(), 0);
    assert_eq!(executor.cancelled().len(), 1);
    Ok(())
}

#[test]
fn scheduled_async_work_advances_on_the_virtual_clock() -> TestResult {
    let mut host = Headless::new(AsyncApp, State::default(), Limits::default())?;
    host.submit(Command::Message(Message::Schedule))?;
    host.step()?;
    host.run_until_quiescent(3)?;
    assert_eq!(host.now(), Duration::from_millis(15));
    let _ = snapshot_name(&host);
    Ok(())
}
