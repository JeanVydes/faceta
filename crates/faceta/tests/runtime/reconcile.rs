//! Reconciliation coverage: keyed identity, reorder, teardown and dirty phases.

use std::io;

use faceta::{
    core::{
        identity::{NodeKey, SemanticPath},
        runtime::{Application, Command, Limits, Snapshot, Update},
        view::{Action, Node, NodeKind, SemanticRole, Semantics},
    },
    headless::Headless,
    layout::{Axis, LayoutStyle},
    style::{Color, Length, Style},
};

use super::fixtures::TestResult;

const ROW: SemanticRole = SemanticRole::new("fixture.list", "row");

#[derive(Clone, Copy)]
enum Message {
    Reverse,
    Remove(u8),
    Highlight(u8),
    ChangeKind,
}

#[derive(Default)]
struct State {
    items: Vec<u8>,
    alternate_kind: bool,
}

struct List {
    root: NodeKey,
}

impl List {
    fn new() -> TestResult<Self> {
        Ok(Self { root: key("list")? })
    }
}

fn row_key(item: u8) -> NodeKey {
    match item {
        0 => NodeKey::from_static("row-0"),
        1 => NodeKey::from_static("row-1"),
        _ => NodeKey::from_static("row-2"),
    }
}

impl Application for List {
    type State = State;
    type Message = Message;
    type Effect = ();

    fn view(&self, state: &State) -> Vec<Node<Message>> {
        let kind = if state.alternate_kind {
            NodeKind::new("alternate-row")
        } else {
            NodeKind::new("row")
        };
        let rows = state.items.iter().map(|item| {
            let item = *item;
            Node::new(row_key(item))
                .kind(kind)
                .style(if item == 0 {
                    Style::new().background(Color::rgb(37, 99, 235))
                } else {
                    Style::new()
                })
                .semantics(
                    Semantics::new(ROW, format!("row {item}"))
                        .bind(Action::Activate, move || Message::Remove(item)),
                )
        });
        vec![
            Node::new(self.root.clone())
                .kind(NodeKind::new("panel"))
                .layout(LayoutStyle::flex(Axis::Vertical).gap(Length::units(4)))
                .children(rows),
        ]
    }

    fn update(&self, state: &mut State, message: Message, _: &mut Update<'_, Message>) {
        match message {
            Message::Reverse => state.items.reverse(),
            Message::Remove(item) => state.items.retain(|current| *current != item),
            Message::Highlight(item) => {
                if let Some(position) = state.items.iter().position(|current| *current == item) {
                    let moved = state.items.remove(position);
                    state.items.insert(0, moved);
                }
            }
            Message::ChangeKind => state.alternate_kind = !state.alternate_kind,
        }
    }
}

fn key(value: &str) -> Result<NodeKey, io::Error> {
    value
        .parse()
        .map_err(|_| io::Error::other(format!("invalid key {value:?}")))
}

fn host(items: Vec<u8>) -> TestResult<Headless<List>> {
    Ok(Headless::new(
        List::new()?,
        State {
            items,
            alternate_kind: false,
        },
        Limits::default(),
    )?)
}

fn path(value: &str) -> TestResult<SemanticPath> {
    Ok(value.parse()?)
}

fn node_id(snapshot: &Snapshot, value: &str) -> TestResult<faceta::core::identity::NodeId> {
    snapshot
        .find(&path(value)?)
        .map(|node| node.id())
        .ok_or_else(|| io::Error::other("missing node").into())
}

#[test]
fn reorder_preserves_identity_and_marks_moved_rows() -> TestResult {
    let mut host = host(vec![0, 1, 2])?;
    let before = [
        node_id(&host.runtime().snapshot(), "/list/row-0")?,
        node_id(&host.runtime().snapshot(), "/list/row-1")?,
        node_id(&host.runtime().snapshot(), "/list/row-2")?,
    ];

    host.submit(Command::Message(Message::Reverse))?;
    let step = host
        .step()?
        .ok_or_else(|| io::Error::other("expected a turn"))?;
    assert!(step.commit.is_some());

    let after = host.runtime().snapshot();
    for (index, expected) in before.iter().enumerate() {
        let value = format!("/list/row-{index}");
        let node = after
            .find(&path(&value)?)
            .ok_or_else(|| io::Error::other("row disappeared"))?;
        assert_eq!(node.id(), *expected, "reorder must preserve {value}");
        // Reversing [0, 1, 2] keeps the middle row at index 1.
        assert_eq!(
            node.dirty().moved,
            index != 1,
            "{value} moved flag should follow its index"
        );
    }
    Ok(())
}

#[test]
fn removal_retires_only_the_removed_row() -> TestResult {
    let mut host = host(vec![0, 1, 2])?;
    let kept = node_id(&host.runtime().snapshot(), "/list/row-1")?;

    host.submit(Command::Message(Message::Remove(0)))?;
    host.step()?;

    let after = host.runtime().snapshot();
    assert!(after.find(&path("/list/row-0")?).is_none());
    assert_eq!(node_id(&after, "/list/row-1")?, kept);
    Ok(())
}

#[test]
fn unchanged_nodes_report_no_dirty_phase() -> TestResult {
    let mut host = host(vec![0, 1])?;
    host.submit(Command::Message(Message::Remove(1)))?;
    host.step()?;

    let snapshot = host.runtime().snapshot();
    let root = snapshot
        .find(&path("/list")?)
        .ok_or_else(|| io::Error::other("missing root"))?;
    let kept = snapshot
        .find(&path("/list/row-0")?)
        .ok_or_else(|| io::Error::other("missing kept row"))?;
    assert!(!root.dirty().any(), "the root did not change");
    assert!(!kept.dirty().style, "the kept row did not change style");
    Ok(())
}

#[test]
fn style_change_is_reported_as_a_style_phase() -> TestResult {
    let mut host = host(vec![1])?;
    host.submit(Command::Message(Message::Highlight(1)))?;
    host.step()?;

    let snapshot = host.runtime().snapshot();
    let row = snapshot
        .find(&path("/list/row-1")?)
        .ok_or_else(|| io::Error::other("missing row"))?;
    assert!(row.dirty().style);
    Ok(())
}

#[test]
fn kind_change_replaces_the_retained_instance() -> TestResult {
    let mut host = host(vec![0])?;
    let before = node_id(&host.runtime().snapshot(), "/list/row-0")?;

    host.submit(Command::Message(Message::ChangeKind))?;
    host.step()?;

    let after = host.runtime().snapshot();
    let replaced = node_id(&after, "/list/row-0")?;
    assert_ne!(replaced, before);
    Ok(())
}
