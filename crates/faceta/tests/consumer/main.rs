//! Compiles the conformance app as an external consumer would.
//!
//! This integration test depends only on the `faceta` facade, exactly like an
//! application outside the workspace. It runs the same declaration through
//! the headless host and checks that the public API is enough on its own.

use faceta::{
    core::{
        identity::NodeKey,
        runtime::{Application, Command, Limits, Outcome, Update},
        view::{Action, Node, NodeKind, SemanticRole, Semantics},
    },
    headless::Headless,
    inspect::Target,
    layout::{Axis, LayoutStyle},
    style::{Color, Length, Style},
};

const SUBMIT: SemanticRole = SemanticRole::new("consumer", "submit");

#[derive(Default)]
struct State {
    count: u32,
}

struct Consumer {
    trigger: NodeKey,
}

impl Application for Consumer {
    type State = State;
    type Message = ();
    type Effect = ();

    fn view(&self, state: &State) -> Vec<Node<()>> {
        let trigger = Node::new(self.trigger.clone())
            .kind(NodeKind::new("button"))
            .layout(LayoutStyle::flex(Axis::Horizontal).padding(Length::units(4)))
            .style(
                Style::new()
                    .background(Color::rgb(37, 99, 235))
                    .rounded(Length::units(4)),
            )
            .semantics(
                Semantics::new(SUBMIT, format!("pressed {}", state.count))
                    .bind(Action::Activate, || ()),
            );
        vec![
            Node::new(NodeKey::from_static("app"))
                .kind(NodeKind::new("panel"))
                .children([trigger]),
        ]
    }

    fn update(&self, state: &mut State, (): (), _: &mut Update<'_, (), ()>) {
        state.count = state.count.saturating_add(1);
    }
}

#[test]
fn external_consumer_uses_only_the_facade() -> Result<(), Box<dyn std::error::Error>> {
    let trigger = NodeKey::from_static("trigger");
    let path: faceta::core::identity::SemanticPath = "/app/trigger".parse()?;
    let mut host = Headless::new(
        Consumer {
            trigger: trigger.clone(),
        },
        State::default(),
        Limits::default(),
    )?;
    let snapshot = host.runtime().snapshot();
    let target = Target::find(&snapshot, &path).ok_or("missing trigger")?;
    host.submit(Command::Action(target.request(Action::Activate)))?;
    let step = host.step()?.ok_or("missing turn")?;
    assert_eq!(step.receipt.outcome, Outcome::Applied);
    Ok(())
}
