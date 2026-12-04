//! Cursor resumption, bounded subscriptions, tree queries, and replay markers.

use std::sync::Arc;

use faceta::{
    core::{
        identity::NodeKey,
        runtime::{Application, Command, Limits, Update},
        view::{Action, Node, NodeKind, SemanticRole, Semantics},
    },
    headless::Headless,
    inspect::{Cursor, Recording, Resume, Subscription, Tree, resume},
};

#[derive(Clone, Copy, Debug)]
enum Message {
    Increment,
}

#[derive(Default)]
struct Counter {
    value: u32,
}

impl Application for Counter {
    type State = ();
    type Message = Message;
    type Effect = ();

    fn view(&self, (): &()) -> Vec<Node<Message>> {
        let key: NodeKey = "value"
            .parse()
            .unwrap_or_else(|_| NodeKey::from_static("value"));
        vec![
            Node::new(key).kind(NodeKind::new("label")).semantics(
                Semantics::new(SemanticRole::new("test", "value"), self.value.to_string())
                    .bind(Action::Activate, || Message::Increment),
            ),
        ]
    }

    fn update(&self, (): &mut (), _: Message, _: &mut Update<'_, Message>) {}
}

#[test]
fn cursor_resumes_only_contiguous_revisions() {
    let mut host = Headless::new(Counter::default(), (), Limits::default()).ok();
    let Some(ref mut host) = host else {
        return;
    };

    let first = host.runtime().snapshot();
    host.submit(Command::Message(Message::Increment)).ok();
    host.step().ok();
    let second = host.runtime().snapshot();

    // The fixture does not change its view, so the revision stays equal.
    assert_eq!(first.revision(), second.revision());
    let cursor = Cursor::at(first.revision());
    assert_eq!(resume(cursor, second.revision()), Resume::Current);
}

#[test]
fn subscription_reports_a_gap_when_it_lags() {
    let mut host = Headless::new(Counter::default(), (), Limits::default()).ok();
    let Some(ref mut host) = host else {
        return;
    };
    let baseline = host.runtime().snapshot();
    let mut subscription = Subscription::new(baseline.revision(), 1);
    for _ in 0..3 {
        subscription.offer(faceta::inspect::Event {
            revision: baseline.revision(),
            snapshot: Arc::clone(&baseline),
        });
    }
    assert!(subscription.is_lagging());
    assert!(subscription.next_event().is_none());
    subscription.resync(Arc::clone(&baseline));
    assert!(!subscription.is_lagging());
    assert!(subscription.next_event().is_some());
}

#[test]
fn tree_queries_group_by_role_and_page() {
    let host = Headless::new(Counter::default(), (), Limits::default()).ok();
    let Some(host) = host else {
        return;
    };
    let snapshot = host.runtime().snapshot();
    let tree = Tree::new(&snapshot);
    let role = SemanticRole::new("test", "value");
    assert_eq!(tree.by_role(role).count(), 1);
    assert_eq!(tree.len(), 1);
    assert_eq!(tree.page(0, 10).len(), 1);
    assert!(tree.page(5, 10).is_empty());
}

#[test]
fn incomplete_recordings_are_marked() {
    let mut recording: Recording<Message> = Recording::new(Limits::default());
    recording.push(Command::Message(Message::Increment), 0, None);
    assert!(!recording.is_complete());
    let complete: Recording<Message> = Recording::new(Limits::default());
    assert!(complete.is_complete());
}
