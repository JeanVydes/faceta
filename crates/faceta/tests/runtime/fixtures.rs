use std::{error::Error, io};

use faceta::{
    core::{
        identity::{NodeId, NodeKey, SemanticPath},
        runtime::{Application, Command, Outcome, Snapshot, Step, Update},
        view::{Action, Node, NodeKind, SemanticRole, Semantics},
    },
    headless::Headless,
};

pub(super) type TestResult<T = ()> = Result<T, Box<dyn Error>>;

pub(super) const COUNTER: SemanticRole = SemanticRole::new("fixture.counter", "button");
pub(super) const LABEL: SemanticRole = SemanticRole::new("fixture.counter", "label");

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Mode {
    #[default]
    Enabled,
    Disabled,
    Removed,
    Replaced,
    Duplicate,
}

#[derive(Default)]
pub(super) struct State {
    pub(super) mode: Mode,
    value: u32,
    elapsed_millis: u128,
    reverse: bool,
}

impl State {
    pub(super) fn with_mode(mode: Mode) -> Self {
        Self {
            mode,
            ..Self::default()
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Message {
    Increment,
    Reverse,
    SetMode(Mode),
    ReadTime,
    Schedule,
    FaultAfterScheduling,
    NoOp,
}

pub(super) struct Counter {
    pub(super) trigger: SemanticPath,
    pub(super) output: SemanticPath,
    root_key: NodeKey,
    trigger_key: NodeKey,
    output_key: NodeKey,
}

impl Counter {
    pub(super) fn new() -> TestResult<Self> {
        Ok(Self {
            trigger: "/counter/increment".parse()?,
            output: "/counter/value".parse()?,
            root_key: "counter".parse()?,
            trigger_key: "increment".parse()?,
            output_key: "value".parse()?,
        })
    }
}

impl Application for Counter {
    type State = State;
    type Message = Message;
    type Effect = ();

    fn view(&self, state: &State) -> Vec<Node<Message>> {
        let output = Node::new(self.output_key.clone())
            .kind(NodeKind::new("label"))
            .semantics(Semantics::new(
                LABEL,
                format!("{} at {} ms", state.value, state.elapsed_millis),
            ));
        let mut children = vec![output];
        match state.mode {
            Mode::Enabled | Mode::Disabled => children.push(
                Node::new(self.trigger_key.clone())
                    .kind(NodeKind::new("button"))
                    .semantics(
                        Semantics::new(COUNTER, "Increment")
                            .enabled(state.mode == Mode::Enabled)
                            .bind(Action::Activate, || Message::Increment),
                    ),
            ),
            Mode::Replaced => children.push(
                Node::new(self.trigger_key.clone()).semantics(Semantics::new(LABEL, "Replacement")),
            ),
            Mode::Duplicate => children.push(
                Node::new(self.output_key.clone())
                    .semantics(Semantics::new(LABEL, "Duplicate path")),
            ),
            Mode::Removed => {}
        }
        if state.reverse {
            children.reverse();
        }
        vec![
            Node::new(self.root_key.clone())
                .kind(NodeKind::new("panel"))
                .children(children),
        ]
    }

    fn update(&self, state: &mut State, message: Message, context: &mut Update<'_, Message>) {
        match message {
            Message::Increment => state.value = state.value.saturating_add(1),
            Message::Reverse => state.reverse = !state.reverse,
            Message::SetMode(mode) => state.mode = mode,
            Message::ReadTime => state.elapsed_millis = context.now().as_millis(),
            Message::Schedule | Message::FaultAfterScheduling => {
                if context.defer(Message::Increment).is_ok() {
                    state.value = state.value.saturating_add(1);
                }
                if matches!(message, Message::FaultAfterScheduling) {
                    state.mode = Mode::Duplicate;
                }
            }
            Message::NoOp => {}
        }
    }
}

pub(super) fn step(host: &mut Headless<Counter>) -> TestResult<Step> {
    host.step()?
        .ok_or_else(|| io::Error::other("expected a queued command").into())
}

pub(super) fn apply(host: &mut Headless<Counter>, command: Command<Message>) -> TestResult<Step> {
    let id = host.submit(command)?;
    let result = step(host)?;
    assert_eq!(result.receipt.command, id);
    assert_eq!(result.receipt.outcome, Outcome::Applied);
    Ok(result)
}

pub(super) fn node_id(snapshot: &Snapshot, path: &SemanticPath) -> TestResult<NodeId> {
    snapshot
        .find(path)
        .map(|node| node.id())
        .ok_or_else(|| io::Error::other("expected a mounted control").into())
}

pub(super) fn value<'a>(snapshot: &'a Snapshot, path: &SemanticPath) -> TestResult<&'a str> {
    snapshot
        .find(path)
        .and_then(|node| node.semantics())
        .map(|semantics| semantics.name())
        .ok_or_else(|| io::Error::other("expected an observable value").into())
}

pub(super) fn host() -> TestResult<(Headless<Counter>, SemanticPath, SemanticPath)> {
    let app = Counter::new()?;
    let trigger = app.trigger.clone();
    let output = app.output.clone();
    Ok((
        Headless::new(app, State::default(), Default::default())?,
        trigger,
        output,
    ))
}
