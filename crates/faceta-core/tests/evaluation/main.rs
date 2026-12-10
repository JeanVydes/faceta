//! Dependency-aware evaluation: memo reuse, invalidation, teardown and work counts.

mod fixtures;

use std::{cell::RefCell, collections::BTreeMap, io, rc::Rc, time::Duration};

use faceta_core::{
    identity::NodeKey,
    runtime::{
        Application, Command, Limits, MemoStore, Runtime, TraceEvent, Update, ViewContext, ViewWork,
    },
    view::{Node, NodeKind, SemanticRole, Semantics},
};

use crate::fixtures::TestResult;

const ROW: SemanticRole = SemanticRole::new("fixture.evaluation", "row");

/// Messages the fixture application understands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Message {
    /// Changes the leaf value.
    Leaf(u32),
    /// Adds or removes the dynamic component.
    Toggle,
    /// Changes nothing.
    NoOp,
}

#[derive(Default)]
struct State {
    leaf: u32,
    dynamic: bool,
}

type Runs = Rc<RefCell<Vec<usize>>>;

/// The application under test: `rows` stable memoized components and one
/// changing leaf.
struct Tree {
    rows: usize,
    runs: Runs,
    root: NodeKey,
}

impl Tree {
    fn new(rows: usize) -> Self {
        Self {
            rows,
            runs: Runs::default(),
            root: NodeKey::from_static("tree"),
        }
    }

    fn runs(&self) -> Runs {
        Rc::clone(&self.runs)
    }

    fn row(&self, context: &mut ViewContext<'_, Message>, index: usize) -> Node<Message> {
        let runs = Rc::clone(&self.runs);
        context.memo(format!("row-{index}"), move |_| {
            runs.borrow_mut().push(index);
            Node::new(row_key(index))
                .kind(NodeKind::new("row"))
                .semantics(Semantics::new(ROW, format!("row {index}")))
        })
    }

    fn leaf(&self, context: &mut ViewContext<'_, Message>, value: u32) -> Node<Message> {
        context.watch("leaf", value);
        context.memo("leaf", move |context| {
            context.watch("leaf", value);
            Node::new(NodeKey::from_static("leaf"))
                .kind(NodeKind::new("leaf"))
                .semantics(Semantics::new(ROW, format!("leaf {value}")))
        })
    }

    fn dynamic(&self, context: &mut ViewContext<'_, Message>, present: bool) -> Node<Message> {
        context.watch("dynamic", present);
        context.memo("dynamic", |_| {
            Node::new(NodeKey::from_static("dynamic"))
                .kind(NodeKind::new("dynamic"))
                .semantics(Semantics::new(ROW, "dynamic"))
        })
    }
}

impl Application for Tree {
    type State = State;
    type Message = Message;
    type Effect = ();

    fn view(&self, state: &State) -> Vec<Node<Message>> {
        let rows = (0..self.rows).map(|index| {
            Node::new(row_key(index)).semantics(Semantics::new(ROW, format!("row {index}")))
        });
        let mut children: Vec<Node<Message>> = rows.collect();
        if state.dynamic {
            children.push(
                Node::new(NodeKey::from_static("dynamic"))
                    .semantics(Semantics::new(ROW, "dynamic")),
            );
        }
        children.push(
            Node::new(NodeKey::from_static("leaf"))
                .semantics(Semantics::new(ROW, format!("leaf {}", state.leaf))),
        );
        vec![Node::new(self.root.clone()).children(children)]
    }

    fn compose(&self, state: &State, context: &mut ViewContext<'_, Message>) -> Vec<Node<Message>> {
        // The projections are declared before the memos that read them, which
        // is the order the store requires for reuse.
        context.watch("leaf", state.leaf);
        context.watch("dynamic", state.dynamic);
        let mut children: Vec<Node<Message>> = (0..self.rows)
            .map(|index| self.row(context, index))
            .collect();
        if state.dynamic {
            children.push(self.dynamic(context, state.dynamic));
        }
        children.push(self.leaf(context, state.leaf));
        vec![Node::new(self.root.clone()).children(children)]
    }

    fn update(&self, state: &mut State, message: Message, _: &mut Update<'_, Message>) {
        match message {
            Message::Leaf(value) => state.leaf = value,
            Message::Toggle => state.dynamic = !state.dynamic,
            Message::NoOp => {}
        }
    }
}

/// Keys are unique among siblings, so each row needs its own.
fn row_key(index: usize) -> NodeKey {
    let mut name = String::from("row-");
    name.push_str(&index.to_string());
    name.parse()
        .unwrap_or_else(|_| NodeKey::from_static("row-invalid"))
}

fn host(rows: usize, state: State) -> TestResult<(Runtime<Tree>, Runs)> {
    let app = Tree::new(rows);
    let runs = app.runs();
    Ok((Runtime::new(app, state, Limits::default())?, runs))
}

fn turn(runtime: &mut Runtime<Tree>, message: Message) -> TestResult<ViewWork> {
    runtime.submit(Command::Message(message))?;
    runtime
        .step(Duration::ZERO)?
        .ok_or_else(|| io::Error::other("expected a turn"))?;
    Ok(runtime.view_work())
}

/// The published text of every node, by semantic path.
fn text_by_path(runtime: &Runtime<Tree>) -> BTreeMap<String, String> {
    runtime
        .snapshot()
        .nodes()
        .iter()
        .map(|node| (node.path().to_string(), node.text().to_owned()))
        .collect()
}

#[test]
fn a_stable_tree_evaluates_only_the_changed_leaf() -> TestResult {
    let (mut runtime, runs) = host(50, State::default())?;
    assert_eq!(
        runs.borrow().len(),
        50,
        "the first pass evaluates every row"
    );
    assert_eq!(
        runtime.view_work(),
        ViewWork {
            evaluated: 51,
            skipped: 0,
            watched: 2,
            nodes: 1,
        },
        "mounting runs 50 row bodies plus the leaf"
    );

    let work = turn(&mut runtime, Message::Leaf(1))?;
    assert_eq!(
        work,
        ViewWork {
            evaluated: 1,
            skipped: 50,
            watched: 2,
            nodes: 1,
        },
        "only the leaf memo depends on the changed projection"
    );
    assert_eq!(runs.borrow().len(), 50, "no row body ran again");
    Ok(())
}

#[test]
fn an_unchanged_projection_reuses_every_memo() -> TestResult {
    let (mut runtime, _) = host(50, State::default())?;
    let work = turn(&mut runtime, Message::NoOp)?;
    assert_eq!(
        work,
        ViewWork {
            evaluated: 0,
            skipped: 51,
            watched: 2,
            nodes: 1,
        },
        "a turn that changes nothing runs no body"
    );
    Ok(())
}

#[test]
fn removing_a_component_stops_its_invalidation() -> TestResult {
    let (mut runtime, _) = host(
        2,
        State {
            leaf: 0,
            dynamic: true,
        },
    )?;

    let work = turn(&mut runtime, Message::Toggle)?;
    assert_eq!(
        work,
        ViewWork {
            evaluated: 0,
            skipped: 3,
            watched: 2,
            nodes: 1,
        },
        "removal itself runs no body; the dynamic memo is no longer consulted"
    );
    assert!(
        !text_by_path(&runtime)
            .keys()
            .any(|path| path.ends_with("/dynamic")),
        "the dynamic node is gone"
    );

    let work = turn(&mut runtime, Message::Leaf(7))?;
    assert_eq!(work.evaluated, 1, "only the leaf runs after removal");
    assert_eq!(work.skipped, 2, "both rows were reused");
    Ok(())
}

#[test]
fn removed_components_shrink_the_memo_store() -> TestResult {
    let app = Tree::new(3);
    let mut store = MemoStore::new();
    app.compose(
        &State {
            leaf: 0,
            dynamic: true,
        },
        &mut ViewContext::new(&mut store),
    );
    assert_eq!(store.len(), 5, "3 rows, dynamic and leaf");

    // One pass sees the dynamic component disappear: the entry is not
    // visited, so the pass drops it.
    let state = State {
        leaf: 0,
        dynamic: false,
    };
    let mut context = ViewContext::new(&mut store);
    context.watch("leaf", state.leaf);
    context.watch("dynamic", state.dynamic);
    for index in 0..3 {
        app.row(&mut context, index);
    }
    app.leaf(&mut context, state.leaf);
    context.finish();
    assert_eq!(store.len(), 4, "the dynamic entry is dropped");
    assert!(!store.keys().any(|key| key.as_str() == "dynamic"));
    Ok(())
}

#[test]
fn multiple_watches_of_one_key_compare_once_per_pass() -> TestResult {
    let mut store = MemoStore::<()>::new();
    {
        let mut context = ViewContext::new(&mut store);
        context.watch("same", 1_u32);
        context.watch("same", 1_u32);
        context.watch("other", 2_u32);
        assert_eq!(
            context.work().watched,
            2,
            "one fingerprint per key per pass"
        );
    }

    let mut store = MemoStore::<()>::new();
    let mut first = true;
    for _ in 0..2 {
        let mut context = ViewContext::new(&mut store);
        context.watch("shared", "v");
        context.memo("a", |context| {
            context.watch("shared", "v");
            Node::new(NodeKey::from_static("a"))
        });
        context.memo("b", |context| {
            context.watch("shared", "v");
            Node::new(NodeKey::from_static("b"))
        });
        let work = context.finish();
        if first {
            assert_eq!(work.evaluated, 2, "the first pass builds both memos");
            first = false;
        } else {
            assert_eq!(
                work,
                ViewWork {
                    evaluated: 0,
                    skipped: 2,
                    watched: 1,
                    nodes: 0,
                },
                "two memos sharing a key share one comparison"
            );
        }
    }
    Ok(())
}

#[test]
fn a_cycle_attempt_terminates_without_consulting_the_store() -> TestResult {
    let mut store = MemoStore::<()>::new();
    let mut context = ViewContext::new(&mut store);
    let node = context.memo("outer", |context| {
        context.memo("inner", |context| {
            // Re-entering a key that is already evaluating must not read the
            // store again: the body runs once more and returns.
            context.memo("outer", |_| {
                Node::new(NodeKey::from_static("again"))
                    .child(Node::new(NodeKey::from_static("marker")))
            })
        })
    });
    assert_eq!(
        node.child_count(),
        1,
        "the innermost body produced the node"
    );
    assert_eq!(
        context.finish(),
        ViewWork {
            evaluated: 3,
            skipped: 0,
            watched: 0,
            nodes: 0,
        },
        "each body ran exactly once and no half-built entry was reused"
    );
    assert_eq!(store.len(), 2, "the re-entrant body is not memoized");
    Ok(())
}

#[test]
fn warm_and_cold_stores_produce_the_same_nodes() -> TestResult {
    let (mut cold, _) = host(
        4,
        State {
            leaf: 0,
            dynamic: true,
        },
    )?;
    let (mut warm, _) = host(
        4,
        State {
            leaf: 0,
            dynamic: true,
        },
    )?;
    turn(&mut cold, Message::Leaf(3))?;
    turn(&mut warm, Message::Leaf(1))?;
    let work = turn(&mut warm, Message::Leaf(3))?;
    assert_eq!(work.evaluated, 1, "the warm pass is incremental");
    assert_eq!(work.skipped, 5, "the other memos were reused");

    assert_eq!(
        text_by_path(&cold),
        text_by_path(&warm),
        "memoization preserves the published tree"
    );
    assert_eq!(cold.snapshot().nodes().len(), warm.snapshot().nodes().len());
    Ok(())
}

#[test]
fn the_trace_records_the_work_of_each_turn() -> TestResult {
    let (mut runtime, _) = host(2, State::default())?;
    runtime.submit(Command::Message(Message::Leaf(1)))?;
    let step = runtime
        .step(Duration::ZERO)?
        .ok_or_else(|| io::Error::other("expected a turn"))?;
    let command = step.receipt.command;
    let work = runtime.view_work();
    assert_eq!(work.evaluated, 1);
    assert!(
        runtime
            .trace()
            .any(|event| *event == TraceEvent::Evaluated { command, work }),
        "the trace reports the pass that ran"
    );
    Ok(())
}
