//! Streaming text simulation.
//!
//! The assistant's reply arrives in chunks, as it would over a network. Each
//! chunk appends to the confirmed text of a field, so the node's measured size
//! grows with the content and the layout is re-solved on every frame. This is
//! the dynamic-resize case: a box whose size depends entirely on how much text
//! it eventually holds.

use std::error::Error;

use faceta::{
    core::{
        identity::NodeKey,
        runtime::{Application, Command, Limits, Update},
        text::{Field, FieldOptions},
        view::{Node, NodeKind, SemanticRole, Semantics},
    },
    headless::Headless,
    layout::{Axis, Dimension, LayoutStyle, Length, Size},
    style::{Color, Decoration, FontStyle, Style, TextStyle, Weight},
};

/// One chunk of the streamed reply.
const CHUNKS: [&str; 10] = [
    "The event stream ",
    "drops after the ",
    "laptop sleeps. ",
    "The socket goes ",
    "half-open, so the ",
    "client never sees ",
    "an error and waits ",
    "forever. Treating 25 ",
    "seconds of silence as ",
    "a failure fixes it.",
];

#[derive(Clone, Copy, Debug)]
enum Message {
    Chunk(&'static str),
}

struct State {
    reply: Field,
}

impl Default for State {
    fn default() -> Self {
        Self {
            reply: Field::new(FieldOptions {
                multiline: true,
                ..FieldOptions::default()
            }),
        }
    }
}

struct Streaming;

impl Application for Streaming {
    type State = State;
    type Message = Message;
    type Effect = ();

    fn view(&self, state: &State) -> Vec<Node<Message>> {
        let heading = Node::new(NodeKey::from_static("heading"))
            .kind(NodeKind::new("heading"))
            .layout(LayoutStyle::flex(Axis::Horizontal).padding(Length::units(2)))
            .style(
                Style::new().text(
                    TextStyle::new()
                        .size(Length::units(18))
                        .weight(Weight::Bold)
                        .color(Color::rgb(237, 237, 240)),
                ),
            )
            .semantics(Semantics::new(
                SemanticRole::new("stream", "heading"),
                "Assistant",
            ));

        // The reply box is the dynamic one: its height follows the text.
        let reply = Node::new(NodeKey::from_static("reply"))
            .kind(NodeKind::new("message"))
            .layout(
                LayoutStyle::flex(Axis::Vertical)
                    .size(Size::new(
                        Dimension::Length(Length::units(360)),
                        Dimension::Auto,
                    ))
                    .padding(Length::units(6)),
            )
            .style(
                Style::new()
                    .background(Color::rgb(31, 31, 33))
                    .rounded(Length::units(8))
                    .text(
                        TextStyle::new()
                            .size(Length::units(13))
                            .color(Color::rgb(228, 228, 231))
                            .wrap(faceta::style::Wrap::Word),
                    ),
            )
            .semantics(Semantics::new(
                SemanticRole::new("stream", "reply"),
                state.reply.value().to_owned(),
            ));

        let note = Node::new(NodeKey::from_static("note"))
            .kind(NodeKind::new("label"))
            .layout(LayoutStyle::flex(Axis::Horizontal).padding(Length::units(2)))
            .style(
                Style::new().text(
                    TextStyle::new()
                        .size(Length::units(11))
                        .style(FontStyle::Italic)
                        .decoration(Decoration::Underline)
                        .color(Color::rgb(148, 148, 155)),
                ),
            )
            .semantics(Semantics::new(
                SemanticRole::new("stream", "note"),
                "streaming…",
            ));

        vec![
            Node::new(NodeKey::from_static("column"))
                .kind(NodeKind::new("column"))
                .layout(
                    LayoutStyle::flex(Axis::Vertical)
                        .gap(Length::units(6))
                        .padding(Length::units(10)),
                )
                .children([heading, reply, note]),
        ]
    }

    fn update(&self, state: &mut State, message: Message, _: &mut Update<'_, Message, ()>) {
        match message {
            Message::Chunk(text) => {
                let _ = state.reply.paste(text);
            }
        }
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut host = Headless::new(Streaming, State::default(), Limits::default())?;
    let viewport = Size::new(Length::units(400), Length::units(400));

    // Feed the chunks one at a time, measuring the reply box after each.
    let mut previous_height = 0.0_f32;
    for chunk in CHUNKS {
        host.submit(Command::Message(Message::Chunk(chunk)))?;
        while host.step()?.is_some() {}
        let snapshot = host.runtime().snapshot();
        let solved = faceta_desktop::layout(&snapshot, viewport)?;
        let path = "/column/reply".parse()?;
        let height = snapshot
            .find(&path)
            .and_then(|node| solved.bounds(node.id()))
            .map_or(0.0, |bounds| bounds.size.height.get());
        println!(
            "chunk {:>2} chars -> reply height {:>6.1}",
            chunk.len(),
            height
        );
        assert!(
            height >= previous_height,
            "the box only grows while streaming"
        );
        previous_height = height;
    }

    let snapshot = host.runtime().snapshot();
    let reply = snapshot
        .find(&"/column/reply".parse()?)
        .and_then(|node| node.semantics())
        .map(|semantics| semantics.name().to_owned())
        .unwrap_or_default();
    let expected: usize = CHUNKS.iter().map(|chunk| chunk.chars().count()).sum();
    assert_eq!(
        reply.chars().count(),
        expected,
        "every chunk was applied exactly once"
    );
    println!(
        "streamed {} characters, final height {previous_height:.1}",
        reply.len()
    );
    Ok(())
}
