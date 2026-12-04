//! Composes a small piece of interface from plain nodes and activates it
//! through the public control API.
//!
//! There are no built-in widgets here. The "button" is a node with a layout,
//! a style, semantics, and an action binding that the application assembled
//! itself.

use std::{
    error::Error,
    io::{self, Write},
};

use faceta::{
    core::{
        identity::{NodeKey, SemanticPath},
        runtime::{Application, Command, Limits, Outcome, Update},
        view::{Action, Node, SemanticRole, Semantics},
    },
    headless::{Headless, Probe},
    inspect::Target,
    layout::{Axis, LayoutStyle},
    style::{Color, Length, Style},
};

struct Counter {
    panel: NodeKey,
    trigger: NodeKey,
    value: NodeKey,
}

enum Message {
    Increment,
}

impl Application for Counter {
    type State = u32;
    type Message = Message;
    type Effect = ();

    fn view(&self, count: &u32) -> Vec<Node<Message>> {
        let label = Node::new(self.value.clone())
            .style(Style::new().background(Color::rgb(63, 63, 70)))
            .semantics(Semantics::new(
                SemanticRole::new("example.counter", "value"),
                count.to_string(),
            ));

        let trigger = Node::new(self.trigger.clone())
            .layout(LayoutStyle::flex(Axis::Horizontal).padding(Length::units(6)))
            .style(
                Style::new()
                    .background(Color::rgb(37, 99, 235))
                    .rounded(Length::units(4)),
            )
            .semantics(
                Semantics::new(SemanticRole::new("example.counter", "button"), "Increment")
                    .bind(Action::Activate, || Message::Increment),
            );

        let panel = Node::new(self.panel.clone())
            .layout(
                LayoutStyle::flex(Axis::Vertical)
                    .gap(Length::units(8))
                    .padding(Length::units(12)),
            )
            .style(
                Style::new()
                    .background(Color::rgb(24, 24, 27))
                    .rounded(Length::units(6)),
            );

        vec![panel.child(label).child(trigger)]
    }

    fn update(&self, count: &mut u32, message: Message, _: &mut Update<'_, Message>) {
        match message {
            Message::Increment => *count = count.saturating_add(1),
        }
    }
}

fn segment(value: &str) -> Result<NodeKey, io::Error> {
    value
        .parse()
        .map_err(|_| io::Error::other(format!("invalid node key {value:?}")))
}

fn main() -> Result<(), Box<dyn Error>> {
    let trigger: SemanticPath = "/counter/increment".parse()?;
    let value: SemanticPath = "/counter/value".parse()?;
    let app = Counter {
        panel: segment("counter")?,
        trigger: segment("increment")?,
        value: segment("value")?,
    };
    let mut host = Headless::new(app, 0, Limits::default())?;

    let initial = host.runtime().snapshot();
    let mut presenter = Probe::new(initial.clone());
    let target = Target::find(&initial, &trigger)
        .ok_or_else(|| io::Error::other("missing Increment control"))?;
    host.submit(Command::Action(target.request(Action::Activate)))?;

    let step = host
        .step()?
        .ok_or_else(|| io::Error::other("no admitted action"))?;
    if step.receipt.outcome != Outcome::Applied {
        return Err(io::Error::other(format!(
            "unexpected action outcome: {:?}",
            step.receipt.outcome
        ))
        .into());
    }
    let commit = step
        .commit
        .ok_or_else(|| io::Error::other("missing counter revision"))?;
    presenter.apply(&commit)?;
    let result = presenter
        .snapshot()
        .find(&value)
        .ok_or_else(|| io::Error::other("missing counter value"))?;
    let name = result
        .semantics()
        .map_or("<unnamed>", |semantics| semantics.name());
    writeln!(
        io::stdout().lock(),
        "revision {}: counter = {name}",
        presenter.snapshot().revision().sequence(),
    )?;
    Ok(())
}
