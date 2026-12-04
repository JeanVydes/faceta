//! A reference application written only with the public facade.
//!
//! It composes a chat-style workspace: a session sidebar, a conversation with
//! a user bubble, markdown-ish text, a code block, a composer, and a footer.
//! The same definition runs on every host:
//!
//! ```sh
//! # Headless: prints the inspected tree and exits.
//! cargo run -p faceta --features headless,terminal,inspect,desktop --example reference_app
//!
//! # Terminal: interactive cells, `q` or `Esc` to quit.
//! cargo run -p faceta --features headless,terminal,inspect,desktop --example reference_app -- terminal
//!
//! # Native window: Vello + wgpu.
//! cargo run -p faceta --features headless,terminal,inspect,desktop --example reference_app -- native
//! ```

use std::{error::Error, time::Duration};

mod icons;
mod markdown;
mod palette;
mod widgets;

use faceta::style::Weight;

use palette::{ACC, BG, HOVER, LINE, MUTE, PANEL, SIDE, TEXT, USER};
use widgets::Progress;

use faceta::{
    core::{
        identity::NodeKey,
        runtime::{Application, Command, Completion, Limits, OperationId, Pending, Update},
        text::{Edit, Field, FieldOptions},
        view::{Action, Node, NodeKind, SemanticRole, Semantics},
    },
    headless::Headless,
    inspect::{Options, summary, tree},
    layout::{Axis, Dimension, LayoutStyle, Length, Size},
    style::{Align, Color, Style, TextStyle},
};

/// Palette of the reference workspace.
/// Nodes that can take focus, in tab order.
const FOCUSABLE: [&str; 2] = ["composer", "send"];

/// One entry in the session sidebar.
struct SessionEntry {
    title: &'static str,
}

const SESSIONS: [SessionEntry; 8] = [
    SessionEntry {
        title: "Fix flaky reconnect in the event stream",
    },
    SessionEntry {
        title: "Sidebar shows stale session titles",
    },
    SessionEntry {
        title: "Migrate config loader to the new format",
    },
    SessionEntry {
        title: "Add keyboard shortcuts to the palette",
    },
    SessionEntry {
        title: "Explain the tile cache eviction",
    },
    SessionEntry {
        title: "Fix footnote numbering in exported PDFs",
    },
    SessionEntry {
        title: "Retry uploads after a dropped connection",
    },
    SessionEntry {
        title: "Profile scroll jank in long transcripts",
    },
];

#[derive(Clone, Debug, PartialEq, Eq)]
enum Message {
    /// Toggles the model menu.
    ToggleModel,
    /// Toggles the theme menu.
    ToggleTheme,
    /// Chooses a model by name.
    ChooseModel(&'static str),
    /// Chooses a theme by name.
    ChooseTheme(&'static str),
    /// An edit command for the composer.
    Edit(faceta::core::text::Edit),
    /// The pointer entered or left a node.
    Hover(Option<faceta::core::identity::NodeId>),
    /// A press started or ended on a node.
    Press(Option<faceta::core::identity::NodeId>),
    /// Focus moved to a node.
    Focus(Option<faceta::core::identity::NodeId>),
    /// One chunk of the streamed assistant reply.
    Chunk(&'static str),
    /// Starts streaming the reply.
    Stream,
    Typed(char),
    Tab,
    ShiftTab,
    Send,
    Pick(usize),
    Dismiss,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Effect {
    Send,
}

/// Chunks of the streamed reply, delivered one turn at a time.
const CHUNKS: [&str; 5] = [
    "The server sends a heartbeat every 10s, but ",
    "stream.ts only reconnects on an error event. ",
    "When the machine sleeps the socket goes ",
    "half-open, so the client waits forever. ",
    "Treating 25s of silence as failure fixes it.",
];

/// The models the header menu offers.
const MODELS: [&str; 3] = ["Claude Sonnet", "Claude Opus", "Claude Haiku"];

/// The themes the header menu offers.
const THEMES: [&str; 4] = ["System", "Light", "Dark", "Sunset"];

struct State {
    /// Whether the model menu is open.
    model_menu: bool,
    /// Whether the theme menu is open.
    theme_menu: bool,
    /// Selected model name.
    model: &'static str,
    /// Selected theme name.
    theme: &'static str,
    /// Session index under the pointer.
    hovered_index: Option<usize>,
    /// Thread scroll offset in logical units.
    scroll: f32,
    /// Composer text and caret.
    composer: Field,
    hovered: Option<faceta::core::identity::NodeId>,
    pressed: Option<faceta::core::identity::NodeId>,
    focused: Option<faceta::core::identity::NodeId>,
    reply: Field,
    /// How many chunks have arrived.
    streamed: usize,
    focus: usize,
    selected: usize,
    sent: Option<bool>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            model_menu: false,
            theme_menu: false,
            model: "Claude Sonnet",
            theme: "System",
            hovered_index: None,
            scroll: 0.0,
            composer: Field::new(FieldOptions {
                placeholder: "Message Claude".to_owned(),
                multiline: true,
                ..FieldOptions::default()
            }),
            hovered: None,
            pressed: None,
            focused: None,
            reply: Field::new(FieldOptions {
                multiline: true,
                ..FieldOptions::default()
            }),
            streamed: 0,
            focus: 0,
            selected: 0,
            sent: None,
        }
    }
}

struct ReferenceApp {
    /// Current logical width, reported by the presenter.
    viewport_width: f32,
}

impl ReferenceApp {
    fn new() -> Self {
        Self {
            viewport_width: 1400.0,
        }
    }
}

/// A static node key.
fn key(segment: &'static str) -> NodeKey {
    NodeKey::from_static(segment)
}

/// A stable key for a session row by index.
fn session_key(index: usize) -> NodeKey {
    match index {
        0 => NodeKey::from_static("s0"),
        1 => NodeKey::from_static("s1"),
        2 => NodeKey::from_static("s2"),
        3 => NodeKey::from_static("s3"),
        4 => NodeKey::from_static("s4"),
        5 => NodeKey::from_static("s5"),
        6 => NodeKey::from_static("s6"),
        _ => NodeKey::from_static("s7"),
    }
}

/// Wraps parsed markdown blocks in one keyed container.
fn markdown_container(root: &'static str, blocks: Vec<markdown::Block>) -> Node<Message> {
    Node::new(NodeKey::from_static(root))
        .kind(NodeKind::new("markdown"))
        .layout(
            LayoutStyle::flex(Axis::Vertical)
                .size(faceta::layout::Size::new(Dimension::Fill, Dimension::Auto))
                .gap(Length::units(4)),
        )
        .children(
            markdown::render(&blocks)
                .into_iter()
                .map(|node| node.map_message(|()| Message::Dismiss)),
        )
}

impl Application for ReferenceApp {
    type State = State;
    type Message = Message;
    type Effect = Effect;

    fn view(&self, state: &State) -> Vec<Node<Message>> {
        // Measurements follow Chat.html: a 268px sidebar with a right border,
        // a centered 760px thread, and a composer with a 28px radius.
        let nav = ["Home", "Search sessions", "New session"]
            .into_iter()
            .enumerate()
            .map(|(index, text)| {
                let node_key = match index {
                    0 => key("home"),
                    1 => key("search"),
                    _ => key("new"),
                };
                Node::new(node_key)
                    .kind(NodeKind::new("nav"))
                    .layout(LayoutStyle::flex(Axis::Horizontal).padding(Length::units(10)))
                    .style(Style::new().text(TextStyle::new().size(Length::units(14)).color(TEXT)))
                    .semantics(Semantics::new(
                        SemanticRole::new("chat", "nav"),
                        text.to_owned(),
                    ))
            });
        let sessions = SESSIONS.iter().enumerate().map(|(index, entry)| {
            let selected = index == state.selected;
            let hovered = state.hovered_index == Some(index);
            Node::new(session_key(index))
                .kind(NodeKind::new("session"))
                .layout(LayoutStyle::flex(Axis::Horizontal).padding(Length::units(4)))
                .interaction(faceta::core::view::Interaction {
                    hovered,
                    ..faceta::core::view::Interaction::REST
                })
                .style(
                    Style::new()
                        .background(if selected || hovered { HOVER } else { SIDE })
                        .rounded(Length::units(10))
                        .text(TextStyle::new().size(Length::units(14)).color(TEXT)),
                )
                .semantics(
                    Semantics::new(SemanticRole::new("chat", "session"), entry.title)
                        .bind(Action::Activate, move || Message::Pick(index)),
                )
        });

        // The sidebar collapses below 760 logical units, like the CSS media
        // query does for phones.
        let narrow = self.viewport_width < 760.0;
        let sidebar = Node::new(key("sidebar"))
            .kind(NodeKind::new("sidebar"))
            .layout(
                LayoutStyle::flex(Axis::Vertical)
                    .size(faceta::layout::Size::new(
                        Dimension::Length(Length::units(268)),
                        Dimension::Fill,
                    ))
                    .padding(Length::units(10))
                    .gap(Length::units(2)),
            )
            .style(
                Style::new()
                    .background(SIDE)
                    .border(faceta::style::Border::all(Length::units(1), LINE)),
            )
            .child(
                Node::new(key("brand"))
                    .kind(NodeKind::new("brand"))
                    .style(
                        Style::new().text(
                            TextStyle::new()
                                .size(Length::units(15))
                                .weight(Weight::Bold)
                                .color(TEXT),
                        ),
                    )
                    .semantics(Semantics::new(SemanticRole::new("chat", "brand"), "Faceta")),
            )
            .children(nav)
            .child(
                Node::new(key("group"))
                    .kind(NodeKind::new("group"))
                    .layout(LayoutStyle::flex(Axis::Horizontal).padding(Length::units(10)))
                    .style(
                        Style::new().text(
                            TextStyle::new()
                                .size(Length::units(12))
                                .weight(Weight::Medium)
                                .color(MUTE),
                        ),
                    )
                    .semantics(Semantics::new(SemanticRole::new("chat", "group"), "Recent")),
            )
            .children(sessions)
            .child(
                Node::new(key("me"))
                    .kind(NodeKind::new("me"))
                    .layout(
                        LayoutStyle::flex(Axis::Horizontal)
                            .padding(Length::units(10))
                            .gap(Length::units(10)),
                    )
                    .style(
                        Style::new()
                            .border(faceta::style::Border::all(Length::units(1), LINE))
                            .text(TextStyle::new().size(Length::units(14)).color(TEXT)),
                    )
                    .child(
                        Node::new(key("avatar"))
                            .kind(NodeKind::new("avatar"))
                            .layout(LayoutStyle::flex(Axis::Horizontal).size(
                                faceta::layout::Size::new(
                                    Dimension::Length(Length::units(30)),
                                    Dimension::Length(Length::units(30)),
                                ),
                            ))
                            .style(Style::new().background(ACC).rounded(Length::units(15)))
                            .semantics(Semantics::new(SemanticRole::new("chat", "avatar"), "Y")),
                    )
                    .child(
                        Progress {
                            key: key("context"),
                            value: 0.17,
                            diameter: Length::units(20),
                            color: ACC,
                            label: "Context".to_owned(),
                        }
                        .view()
                        .map_message(|()| Message::Dismiss),
                    )
                    .semantics(Semantics::new(SemanticRole::new("chat", "me"), "You")),
            );

        // The thread is centered at 760px, as `#thread{max-width:760px;margin:0 auto}`.
        let user_bubble = Node::new(key("user"))
            .kind(NodeKind::new("bubble"))
            .layout(
                LayoutStyle::flex(Axis::Vertical)
                    .align_self(Align::End)
                    .size(faceta::layout::Size::new(
                        Dimension::Length(Length::units(560)),
                        Dimension::Auto,
                    ))
                    .padding(Length::units(10)),
            )
            .style(
                Style::new()
                    .background(USER)
                    .rounded(Length::units(22))
                    .text(TextStyle::new().size(Length::units(16)).color(TEXT)),
            )
            .semantics(Semantics::new(
                SemanticRole::new("chat", "user"),
                "The event stream drops after the laptop sleeps, and the sidebar stops updating until I reload. Can you find out why and fix it?",
            ));

        let menu_button = |name: &'static str, label: String, open: bool| {
            Node::new(key(name))
                .kind(NodeKind::new("button"))
                .layout(LayoutStyle::flex(Axis::Horizontal).padding(Length::units(7)))
                .style(
                    Style::new()
                        .background(if open { HOVER } else { BG })
                        .rounded(Length::units(12))
                        .text(
                            TextStyle::new()
                                .size(Length::units(17))
                                .weight(Weight::Bold)
                                .color(TEXT),
                        ),
                )
                .semantics(Semantics::new(SemanticRole::new("chat", name), label).bind(
                    Action::Activate,
                    move || match name {
                        "model" => Message::ToggleModel,
                        _ => Message::ToggleTheme,
                    },
                ))
        };
        let mut header = Node::new(key("header"))
            .kind(NodeKind::new("header"))
            .layout(
                LayoutStyle::flex(Axis::Horizontal)
                    .padding(Length::units(10))
                    .gap(Length::units(6)),
            )
            .child(menu_button(
                "model",
                state.model.to_owned(),
                state.model_menu,
            ))
            .child(menu_button(
                "theme",
                state.theme.to_owned(),
                state.theme_menu,
            ));
        if state.model_menu {
            let items = MODELS.iter().enumerate().map(|(index, model)| {
                Node::new(match index {
                    0 => key("m0"),
                    1 => key("m1"),
                    _ => key("m2"),
                })
                .layout(LayoutStyle::flex(Axis::Horizontal).padding(Length::units(9)))
                .style(
                    Style::new()
                        .background(if *model == state.model { HOVER } else { PANEL })
                        .rounded(Length::units(10))
                        .text(TextStyle::new().size(Length::units(14)).color(TEXT)),
                )
                .semantics(
                    Semantics::new(SemanticRole::new("chat", "model-option"), *model)
                        .bind(Action::Activate, move || Message::ChooseModel(model)),
                )
            });
            header = header.child(
                Node::new(key("model-menu"))
                    .kind(NodeKind::new("menu"))
                    .layout(
                        LayoutStyle::flex(Axis::Vertical)
                            .size(faceta::layout::Size::new(
                                Dimension::Length(Length::units(220)),
                                Dimension::Auto,
                            ))
                            .padding(Length::units(6))
                            .gap(Length::units(2)),
                    )
                    .style(
                        Style::new()
                            .background(PANEL)
                            .rounded(Length::units(16))
                            .border(faceta::style::Border::all(Length::units(1), LINE))
                            .shadow(faceta::style::Shadow::soft(
                                Length::units(6),
                                Color::rgba(0, 0, 0, 80),
                            )),
                    )
                    .children(items),
            );
        }
        if state.theme_menu {
            let items = THEMES.iter().enumerate().map(|(index, theme)| {
                Node::new(match index {
                    0 => key("t0"),
                    1 => key("t1"),
                    2 => key("t2"),
                    _ => key("t3"),
                })
                .layout(LayoutStyle::flex(Axis::Horizontal).padding(Length::units(9)))
                .style(
                    Style::new()
                        .background(if *theme == state.theme { HOVER } else { PANEL })
                        .rounded(Length::units(10))
                        .text(TextStyle::new().size(Length::units(14)).color(TEXT)),
                )
                .semantics(
                    Semantics::new(SemanticRole::new("chat", "theme-option"), *theme)
                        .bind(Action::Activate, move || Message::ChooseTheme(theme)),
                )
            });
            header = header.child(
                Node::new(key("theme-menu"))
                    .kind(NodeKind::new("menu"))
                    .layout(
                        LayoutStyle::flex(Axis::Vertical)
                            .size(faceta::layout::Size::new(
                                Dimension::Length(Length::units(180)),
                                Dimension::Auto,
                            ))
                            .padding(Length::units(6))
                            .gap(Length::units(2)),
                    )
                    .style(
                        Style::new()
                            .background(PANEL)
                            .rounded(Length::units(16))
                            .border(faceta::style::Border::all(Length::units(1), LINE))
                            .shadow(faceta::style::Shadow::soft(
                                Length::units(6),
                                Color::rgba(0, 0, 0, 80),
                            )),
                    )
                    .children(items),
            );
        }

        let thread = Node::new(key("thread"))
            .kind(NodeKind::new("thread"))
            .layout(
                LayoutStyle::flex(Axis::Vertical)
                    .size(faceta::layout::Size::new(
                        Dimension::Length(Length::units(760)),
                        Dimension::Auto,
                    ))
                    .padding(Length::units(12))
                    .gap(Length::units(14)),
            )
            .child(
                Node::new(key("model-row"))
                    .kind(NodeKind::new("model-row"))
                    .layout(
                        LayoutStyle::flex(Axis::Horizontal)
                            .padding(Length::units(6))
                            .gap(Length::units(6)),
                    )
                    .style(Style::new().text(
                        TextStyle::new().size(Length::units(17)).weight(Weight::Bold).color(TEXT),
                    ))
                    .semantics(Semantics::new(
                        SemanticRole::new("chat", "model"),
                        "Claude Sonnet",
                    )),
            )
            .child(user_bubble)
            .child(
                Node::new(key("thought"))
                    .kind(NodeKind::new("thought"))
                    .layout(LayoutStyle::flex(Axis::Horizontal).padding(Length::units(2)))
                    .style(Style::new().text(
                        TextStyle::new().size(Length::units(14)).color(MUTE),
                    ))
                    .semantics(Semantics::new(
                        SemanticRole::new("chat", "thought"),
                        "Thought for 4s  ›",
                    )),
            )
            .child(markdown_container(
                "md-body",
                markdown::parse(
                    "I'll start with how the client opens the stream and what it does when it goes quiet.\n\n### What's happening\n\nThe server sends a heartbeat every 10 seconds, but `stream.ts` only reconnects on an **error** event. When the machine sleeps, the TCP connection goes half-open: the browser never sees an error, so the client waits forever.\n\nTwo smaller problems make it worse:\n\n- `backoff.ts` resets its delay on every message\n- the sidebar store ignores `session.updated` before the first fetch\n\n### The fix\n\nTreat silence as failure.\n\n```javascript\nconst QUIET_MS = 25_000\n\nfunction watchdog(stream, reconnect) {\n  let timer = setTimeout(fire, QUIET_MS)\n}\n```",
                ),
            ));

        let scroll = Node::new(key("scroll"))
            .kind(NodeKind::new("scroll"))
            .layout(
                LayoutStyle::flex(Axis::Vertical)
                    .size(faceta::layout::Size::new(Dimension::Fill, Dimension::Fill))
                    .padding(Length::units(20))
                    // The thread scrolls inside this viewport.
                    .scrolling(Size::new(0.0, state.scroll)),
            )
            .style(Style::new().background(BG).overflow_hidden())
            .child(thread);

        let composer = Node::new(key("composer"))
            .kind(NodeKind::new("composer"))
            .layout(
                LayoutStyle::flex(Axis::Vertical)
                    .size(faceta::layout::Size::new(
                        Dimension::Length(Length::units(760)),
                        Dimension::Length(Length::units(96)),
                    ))
                    .padding(Length::units(8))
                    .gap(Length::units(4)),
            )
            .style(
                Style::new()
                    .background(PANEL)
                    .rounded(Length::units(28))
                    .border(faceta::style::Border::all(Length::units(1), LINE)),
            )
            .child(
                Node::new(key("field"))
                    .kind(NodeKind::new("field"))
                    .layout(LayoutStyle::flex(Axis::Horizontal).padding(Length::units(8)))
                    .interaction(faceta::core::view::Interaction {
                        focused: true,
                        ..faceta::core::view::Interaction::REST
                    })
                    .style(Style::new().text(TextStyle::new().size(Length::units(16)).color(TEXT)))
                    .semantics(
                        Semantics::new(
                            SemanticRole::new("chat", "field"),
                            if state.composer.value().is_empty() {
                                "Message Claude".to_owned()
                            } else {
                                state.composer.display()
                            },
                        )
                        .bind(Action::Change, || Message::Typed('x')),
                    ),
            )
            .child(
                Node::new(key("send"))
                    .kind(NodeKind::new("button"))
                    .layout(
                        LayoutStyle::flex(Axis::Horizontal)
                            .align_self(Align::End)
                            .size(faceta::layout::Size::new(
                                Dimension::Length(Length::units(36)),
                                Dimension::Length(Length::units(36)),
                            )),
                    )
                    .style(
                        Style::new()
                            .background(if state.composer.value().is_empty() {
                                LINE
                            } else {
                                TEXT
                            })
                            .rounded(Length::units(18)),
                    )
                    .semantics(
                        Semantics::new(SemanticRole::new("chat", "send"), "Send")
                            .enabled(!state.composer.value().is_empty())
                            .bind(Action::Activate, || Message::Send),
                    ),
            );

        let composer_row = Node::new(key("composer-row"))
            .kind(NodeKind::new("composer-row"))
            .layout(
                LayoutStyle::flex(Axis::Vertical)
                    .size(faceta::layout::Size::new(Dimension::Fill, Dimension::Auto))
                    .padding(Length::units(10))
                    .gap(Length::units(6)),
            )
            .style(Style::new().background(BG))
            .child(composer)
            .child(
                Node::new(key("foot"))
                    .kind(NodeKind::new("foot"))
                    .layout(LayoutStyle::flex(Axis::Horizontal).padding(Length::units(8)))
                    .style(Style::new().text(TextStyle::new().size(Length::units(12)).color(MUTE)))
                    .semantics(Semantics::new(
                        SemanticRole::new("chat", "foot"),
                        "This is a simulated chat. Replies are generated locally and may be wrong.",
                    )),
            );

        let main = Node::new(key("main"))
            .kind(NodeKind::new("main"))
            .layout(
                LayoutStyle::flex(Axis::Vertical)
                    .size(faceta::layout::Size::new(Dimension::Fill, Dimension::Fill)),
            )
            .style(Style::new().background(BG))
            .child(header)
            .child(scroll)
            .child(composer_row);

        vec![
            Node::new(key("app"))
                .kind(NodeKind::new("app"))
                .layout(
                    LayoutStyle::flex(Axis::Horizontal)
                        .size(faceta::layout::Size::new(Dimension::Fill, Dimension::Fill)),
                )
                .style(Style::new().background(BG))
                .children(if narrow { Vec::new() } else { vec![sidebar] })
                .child(main),
        ]
    }

    fn update(
        &self,
        state: &mut State,
        message: Message,
        context: &mut Update<'_, Message, Effect>,
    ) {
        match message {
            Message::ToggleModel => {
                state.model_menu = !state.model_menu;
                state.theme_menu = false;
            }
            Message::ToggleTheme => {
                state.theme_menu = !state.theme_menu;
                state.model_menu = false;
            }
            Message::ChooseModel(model) => {
                state.model = model;
                state.model_menu = false;
            }
            Message::ChooseTheme(theme) => {
                state.theme = theme;
                state.theme_menu = false;
            }
            Message::Edit(edit) => {
                let _ = state.composer.apply(edit);
            }
            Message::Hover(target) => state.hovered = target,
            Message::Press(target) => state.pressed = target,
            Message::Focus(target) => state.focused = target,
            Message::Stream => {
                if state.streamed < CHUNKS.len()
                    && let Some(chunk) = CHUNKS.get(state.streamed)
                    && context
                        .schedule(Duration::from_millis(300), Message::Chunk(chunk))
                        .is_err()
                {
                    // A full queue just delays the next chunk.
                }
            }
            Message::Chunk(chunk) => {
                let _ = state.reply.paste(chunk);
                state.streamed = state.streamed.saturating_add(1);
                if state.streamed < CHUNKS.len()
                    && let Some(next) = CHUNKS.get(state.streamed)
                {
                    let _ = context.schedule(Duration::from_millis(300), Message::Chunk(next));
                }
            }
            Message::Typed(ch) => {
                let _ = state.composer.apply(Edit::Insert(ch));
            }
            Message::Tab => {
                state.focus = (state.focus + 1) % FOCUSABLE.len();
                state.focused = None;
                state.hovered = state.focused;
            }
            Message::ShiftTab => {
                state.focus = (state.focus + FOCUSABLE.len() - 1) % FOCUSABLE.len();
                state.focused = None;
            }
            Message::Send => {
                if context.plan(Pending::application(Effect::Send)).is_err() {
                    state.sent = Some(false);
                }
            }
            Message::Pick(index) => state.selected = index,
            Message::Dismiss => state.composer.set_value(""),
        }
    }

    fn effect_completed(
        &self,
        state: &mut State,
        _operation: OperationId,
        completion: Completion<Effect>,
        _context: &mut Update<'_, Message, Effect>,
    ) {
        state.sent = Some(completion == Completion::Finished(Effect::Send));
        state.composer.set_value("");
    }
}

/// Maps a portable input event to an application message.
fn message_for(event: &faceta::core::input::InputEvent) -> Option<Message> {
    use faceta::core::input::{InputEvent, Key, Modifiers};
    match event {
        InputEvent::KeyPressed { key, modifiers } => match key {
            Key::Tab if modifiers.shift => Some(Message::ShiftTab),
            Key::Tab => Some(Message::Tab),
            Key::Enter => Some(Message::Send),
            Key::Escape => Some(Message::Dismiss),
            Key::Backspace => Some(Message::Edit(faceta::core::text::Edit::Backspace)),
            Key::Delete => Some(Message::Edit(faceta::core::text::Edit::Delete)),
            Key::Home => Some(Message::Edit(faceta::core::text::Edit::Home)),
            Key::End => Some(Message::Edit(faceta::core::text::Edit::End)),
            Key::Arrow(faceta::core::input::Direction::Backward) => {
                Some(Message::Edit(faceta::core::text::Edit::Left))
            }
            Key::Arrow(faceta::core::input::Direction::Forward) => {
                Some(Message::Edit(faceta::core::text::Edit::Right))
            }
            Key::Character(ch) if !Modifiers::is_empty(*modifiers) => None,
            Key::Character(ch) => Some(Message::Typed(*ch)),
            _ => None,
        },
        _ => None,
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let mode = std::env::args().nth(1).unwrap_or_default();
    match mode.as_str() {
        "native" => native(),
        _ => headless(),
    }
}

fn headless() -> Result<(), Box<dyn Error>> {
    let mut host = Headless::new(ReferenceApp::new(), State::default(), Limits::default())?;
    let snapshot = host.runtime().snapshot();
    println!("{}", summary(&snapshot));
    println!("{}", tree(&snapshot, Options::default()));

    for ch in "fix the stream".chars() {
        host.submit(Command::Message(Message::Typed(ch)))?;
    }
    host.submit(Command::Message(Message::Send))?;
    while host.step()?.is_some() {}

    println!("after the script: {}", summary(&host.runtime().snapshot()));
    println!("conformance: ok");
    Ok(())
}

/// Runs the same app in a native window, presenting through Vello and wgpu.
fn native() -> Result<(), Box<dyn Error>> {
    use faceta::desktop::faceta_render;
    use faceta::desktop::winit;
    use faceta_desktop::{DesktopConfig, DesktopHandler, InputEvent, run};
    use winit::window::Window;

    struct Presenter {
        host: Headless<ReferenceApp>,
        renderer: Option<faceta_render::GpuRenderer>,
        size: (u32, u32),
        // Shaping is the expensive part, so it is cached per label.
        shaped: std::collections::BTreeMap<String, faceta::desktop::TextLayout>,
        // Wall-clock time since the last frame, fed to the runtime clock so
        // scheduled work (like the streamed reply) can fire.
        last_frame: std::time::Instant,
        // Caret offset inside the composer's text.
        composer_caret: usize,
        // Icons parsed once from their SVG source.
        icons: icons::Set,
        // Pointer and interaction state, routed against the solved boxes.
        pointer: faceta::core::input::Pointer,
        router: faceta_desktop::Router,
        // The interaction each node had in the last frame.
        interaction: std::collections::BTreeMap<
            faceta::core::identity::NodeId,
            faceta::core::view::Interaction,
        >,
    }

    impl Presenter {
        /// Routes pointer events and returns the emitted actions.
        fn route(
            &mut self,
            event: &InputEvent,
            solved: &faceta::layout::LayoutResult<faceta::core::identity::NodeId>,
            snapshot: &faceta::core::runtime::Snapshot,
        ) -> Vec<faceta_desktop::Emitted> {
            // Paint order is snapshot order, so later nodes are on top.
            let areas: Vec<faceta_desktop::HitArea> = snapshot
                .nodes()
                .iter()
                .filter_map(|node| {
                    let bounds = solved.bounds(node.id()).copied()?;
                    Some(faceta_desktop::HitArea::new(node.id(), bounds))
                })
                .collect();
            let portable = match event {
                InputEvent::PointerMoved(pointer) => {
                    self.pointer = *pointer;
                    faceta::core::input::InputEvent::PointerMoved(*pointer)
                }
                InputEvent::PointerPressed(pointer) => {
                    faceta::core::input::InputEvent::PointerPressed(*pointer)
                }
                InputEvent::PointerReleased(pointer) => {
                    faceta::core::input::InputEvent::PointerReleased(*pointer)
                }
                _ => return Vec::new(),
            };
            self.router.route(&portable, &areas)
        }

        /// Records the latest interaction state per node.
        fn observe(&mut self, snapshot: &faceta::core::runtime::Snapshot) {
            let hovered = self.router.hovered();
            let pressed = self.router.pressed();
            let focused = self.router.focused();
            for node in snapshot.nodes() {
                let id = node.id();
                self.interaction.insert(
                    id,
                    faceta::core::view::Interaction {
                        hovered: hovered == Some(id),
                        pressed: pressed == Some(id),
                        focused: focused == Some(id),
                    },
                );
            }
        }
    }

    impl Presenter {
        /// Collects text runs for every labelled node at its box origin.
        fn text_runs(
            &mut self,
            snapshot: &faceta::core::runtime::Snapshot,
            solved: &faceta::layout::LayoutResult<faceta::core::identity::NodeId>,
        ) -> Vec<faceta_render::TextRun> {
            let mut runs = Vec::new();
            for node in snapshot.nodes() {
                let Some(bounds) = solved.bounds(node.id()).copied() else {
                    continue;
                };
                let style = node
                    .style()
                    .text
                    .unwrap_or_else(|| TextStyle::new().size(Length::units(14)));
                let size = style.size.unwrap_or(Length::units(14));
                // Rich text carries its own per-span styles; a plain node
                // falls back to its accessible name.
                let spans: Vec<(String, TextStyle)> = match node.content() {
                    Some(rich) => rich
                        .spans()
                        .iter()
                        .map(|span| (span.text().to_owned(), *span.style()))
                        .collect(),
                    None => node
                        .semantics()
                        .map(|semantics| (semantics.name().to_owned(), style))
                        .into_iter()
                        .collect(),
                };
                if spans.iter().all(|(text, _)| text.trim().is_empty()) {
                    continue;
                }
                let plain: String = spans.iter().map(|(text, _)| text.as_str()).collect();
                // Wrap at the node's own width so shaped lines match the box.
                let available =
                    Length::new((bounds.size.width.get() - 8.0).max(1.0)).unwrap_or(Length::ZERO);
                let cache_key = format!("{plain}|{}|{}", size.get(), available.get());
                if !self.shaped.contains_key(&cache_key) {
                    let Ok(shaped) = faceta::desktop::shape_rich(&spans, available) else {
                        continue;
                    };
                    self.shaped.insert(cache_key.clone(), shaped);
                }
                let Some(shaped) = self.shaped.get(&cache_key) else {
                    continue;
                };
                let Some(font) = shaped.font.clone() else {
                    continue;
                };
                // One run per shaped line, so each line gets its own origin.
                type GlyphLine = (f32, Vec<(u16, f32, f32)>);
                let mut lines: Vec<GlyphLine> = Vec::new();
                for glyph in &shaped.glyphs {
                    match lines.last_mut() {
                        Some((baseline, glyphs)) if (*baseline - glyph.y).abs() < 0.5 => {
                            glyphs.push((glyph.id, glyph.x, glyph.y));
                        }
                        _ => lines.push((glyph.y, vec![(glyph.id, glyph.x, glyph.y)])),
                    }
                }
                for (baseline, glyphs) in lines {
                    runs.push(faceta_render::TextRun {
                        font: font.clone(),
                        size: size.get(),
                        color: style.color.unwrap_or(TEXT),
                        glyphs,
                        origin: (bounds.x + 4.0, bounds.y + baseline),
                    });
                }
            }
            runs
        }
    }

    impl DesktopHandler for Presenter {
        fn attached(&mut self, window: &std::sync::Arc<Window>) {
            // Kick off the streamed reply; its chunks arrive on the clock.
            let _ = self.host.submit(Command::Message(Message::Stream));
            while matches!(self.host.step(), Ok(Some(_))) {}
            let size = window.inner_size();
            self.size = (size.width.max(1), size.height.max(1));
            self.renderer = faceta_render::GpuRenderer::attach(
                std::sync::Arc::clone(window),
                self.size.0,
                self.size.1,
            )
            .ok();
        }

        fn input(&mut self, event: InputEvent) {
            let portable = match event {
                InputEvent::Resized { width, height, .. } => {
                    self.size = (width.max(1.0) as u32, height.max(1.0) as u32);
                    if let Some(renderer) = self.renderer.as_mut() {
                        renderer.resize(self.size.0, self.size.1);
                    }
                    return;
                }
                InputEvent::KeyPressed { key, modifiers } => {
                    faceta::core::input::InputEvent::KeyPressed { key, modifiers }
                }
                InputEvent::PointerMoved(_)
                | InputEvent::PointerPressed(_)
                | InputEvent::PointerReleased(_) => {
                    let snapshot = self.host.runtime().snapshot();
                    let viewport = Size::new(
                        Length::new(self.size.0 as f32).unwrap_or(Length::ZERO),
                        Length::new(self.size.1 as f32).unwrap_or(Length::ZERO),
                    );
                    if let Ok(solved) = faceta_desktop::layout(&snapshot, viewport) {
                        let emitted = self.route(&event, &solved, &snapshot);
                        // Pointer state drives hover and press; the actions a
                        // node bound are dispatched separately by the runtime.
                        let hover = self.router.hovered();
                        let press = self.router.pressed();
                        let focus = self.router.focused();
                        let _ = self.host.submit(Command::Message(Message::Focus(focus)));
                        let _ = self.host.submit(Command::Message(Message::Hover(hover)));
                        let _ = self.host.submit(Command::Message(Message::Press(press)));
                        for action in emitted {
                            let revision = snapshot.revision();
                            let request = action.request(revision);
                            let _ = self.host.submit(Command::Action(request));
                        }
                        while matches!(self.host.step(), Ok(Some(_))) {}
                    }
                    return;
                }
                _ => return,
            };
            if let Some(message) = message_for(&portable) {
                let _ = self.host.submit(Command::Message(message));
                while matches!(self.host.step(), Ok(Some(_))) {}
            }
        }

        fn redraw(&mut self) {
            if self.renderer.is_none() {
                return;
            }
            // Advance the runtime clock by the elapsed real time, then run
            // whatever became due. Steps are bounded so a slow frame cannot
            // lock the loop.
            let elapsed = self.last_frame.elapsed();
            self.last_frame = std::time::Instant::now();
            let _ = self.host.advance_by(elapsed);
            for _ in 0..64 {
                if !matches!(self.host.step(), Ok(Some(_))) {
                    break;
                }
            }
            let snapshot = self.host.runtime().snapshot();
            self.observe(&snapshot);
            // Solve at the real window size so filled boxes match the surface.
            let viewport = Size::new(
                Length::new(self.size.0 as f32).unwrap_or(Length::ZERO),
                Length::new(self.size.1 as f32).unwrap_or(Length::ZERO),
            );
            let Ok(solved) = faceta_desktop::layout(&snapshot, viewport) else {
                return;
            };
            // The composer's caret is drawn from the real shaped geometry.
            let mut caret_shapes = Vec::new();
            if let Some(field) = snapshot.find(
                &"/app/workspace/main/composer/field"
                    .parse()
                    .unwrap_or_else(|_| faceta::core::identity::SemanticPath::empty()),
            ) && let Some(bounds) = solved.bounds(field.id()).copied()
            {
                let style = field
                    .style()
                    .text
                    .unwrap_or_else(|| TextStyle::new().size(Length::units(13)));
                let offset = self
                    .host
                    .runtime()
                    .snapshot()
                    .nodes()
                    .first()
                    .map_or(self.composer_caret, |_| self.composer_caret);
                if let Ok(rect) = faceta::desktop::caret(
                    field.semantics().map_or("", |semantics| semantics.name()),
                    &style,
                    Length::new(bounds.size.width.get()).unwrap_or(Length::ZERO),
                    offset,
                ) {
                    caret_shapes.push(faceta_render::Painted {
                        node: field.id(),
                        bounds: faceta_core::view::Bounds {
                            x: bounds.x + rect.x,
                            y: bounds.y + rect.y,
                            size: Size::new(
                                Length::new(rect.width.max(1.0)).unwrap_or(Length::ZERO),
                                Length::new(rect.height).unwrap_or(Length::ZERO),
                            ),
                        },
                        background: Some(Color::rgb(237, 237, 240)),
                        border: None,
                        radius: faceta::style::Insets::default(),
                        opacity: 1.0,
                        shadows: Vec::new(),
                        gradient: None,
                        clips: false,
                    });
                }
            }
            let painted = faceta_render::paint_boxes(&snapshot, &solved);
            // One arc per progress node, drawn from its resolved box, plus
            // the SVG icons of the sidebar and toolbar.
            let mut shapes = Vec::new();
            if let Some(sidebar) = snapshot.find(
                &"/app/sidebar"
                    .parse()
                    .unwrap_or_else(|_| faceta::core::identity::SemanticPath::empty()),
            ) && let Some(bounds) = solved.bounds(sidebar.id()).copied()
            {
                shapes.extend(icons::draw(&self.icons, bounds, icons::ICON_SIZE));
            }
            for node in snapshot.nodes() {
                let is_progress = node
                    .semantics()
                    .is_some_and(|semantics| semantics.role().name() == "progress");
                if !is_progress {
                    continue;
                }
                let Some(bounds) = solved.bounds(node.id()).copied() else {
                    continue;
                };
                let radius = (bounds.size.width.get() / 2.0 - 2.0).max(1.0);
                let center = (bounds.x + radius + 2.0, bounds.y + radius + 2.0);
                let arc = faceta::icon::Path::arc(
                    center,
                    radius,
                    -std::f32::consts::FRAC_PI_2,
                    -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * 0.17,
                );
                shapes.push(faceta_render::Shape::from_path(&arc, (0.0, 0.0), ACC, 3.0));
            }
            let mut scene = faceta_render::scene(&painted);
            let runs = self.text_runs(&snapshot, &solved);
            if std::env::var_os("FACETA_DEBUG").is_some() {
                for node in snapshot.nodes() {
                    let bounds = solved.bounds(node.id()).copied();
                    let glyphs = runs
                        .iter()
                        .find(|run| {
                            bounds.is_some_and(|boxes| {
                                (run.origin.0 - 3.0 - boxes.x).abs() < 0.01
                                    && (run.origin.1 - 1.0 - boxes.y).abs() < 0.01
                            })
                        })
                        .map_or(0, |run| run.glyphs.len());
                    eprintln!(
                        "{:?} {:?} glyphs={glyphs} name={:?}",
                        node.path(),
                        bounds.map(|boxes| (
                            boxes.x,
                            boxes.y,
                            boxes.size.width.get(),
                            boxes.size.height.get()
                        )),
                        node.semantics().map(|semantics| semantics.name()),
                    );
                }
            }
            for run in runs {
                faceta_render::draw_text(&mut scene, &run);
            }
            for shape in &shapes {
                faceta_render::draw_shape(&mut scene, shape);
            }
            // The caret is appended to the painted boxes of this frame.
            let mut scene = scene;
            for box_ in &caret_shapes {
                let single = faceta_render::scene(std::slice::from_ref(box_));
                scene.append(&single, None);
            }
            if let Some(renderer) = self.renderer.as_mut() {
                let _ = renderer.present(&scene);
            }
        }
    }

    let host = Headless::new(ReferenceApp::new(), State::default(), Limits::default())?;
    run(
        DesktopConfig {
            title: "Faceta reference app".to_owned(),
            size: (1400, 880),
            // Stay open until the user closes the window.
            close_after: None,
        },
        Presenter {
            host,
            renderer: None,
            size: (1400, 880),
            shaped: std::collections::BTreeMap::new(),
            last_frame: std::time::Instant::now(),
            composer_caret: 0,
            icons: icons::Set::new(),
            pointer: faceta::core::input::Pointer::default(),
            router: faceta_desktop::Router::new(),
            interaction: std::collections::BTreeMap::new(),
        },
    )?;
    Ok(())
}
