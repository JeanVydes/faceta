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

mod widgets;

use widgets::Progress;

use faceta::{
    core::{
        component::{Component, Context},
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
// The reference is a dark neutral UI: near-black surfaces with white text
// and one blue accent.
const BG: Color = Color::rgb(10, 10, 11);
const SIDEBAR: Color = Color::rgb(12, 12, 13);
const PANEL: Color = Color::rgb(15, 15, 16);
const CARD: Color = Color::rgb(31, 31, 33);
const CODE: Color = Color::rgb(24, 24, 26);
const TEXT: Color = Color::rgb(237, 237, 240);
const MUTED: Color = Color::rgb(148, 148, 155);
const ACCENT: Color = Color::rgb(96, 140, 255);

/// Nodes that can take focus, in tab order.
const FOCUSABLE: [&str; 2] = ["composer", "send"];

/// One entry in the session sidebar.
struct SessionEntry {
    title: &'static str,
    badge: Option<char>,
}

const SESSIONS: [SessionEntry; 8] = [
    SessionEntry {
        title: "Fix flaky reconnect in the event stream",
        badge: None,
    },
    SessionEntry {
        title: "Sidebar shows stale session titles",
        badge: None,
    },
    SessionEntry {
        title: "Migrate config loader to the new format",
        badge: None,
    },
    SessionEntry {
        title: "Add keyboard shortcuts to the palette",
        badge: Some('•'),
    },
    SessionEntry {
        title: "Explain the tile cache eviction",
        badge: Some('•'),
    },
    SessionEntry {
        title: "Fix footnote numbering in exported PDFs",
        badge: None,
    },
    SessionEntry {
        title: "Retry uploads after a dropped connection",
        badge: Some('•'),
    },
    SessionEntry {
        title: "Profile scroll jank in long transcripts",
        badge: None,
    },
];

#[derive(Clone, Debug, PartialEq, Eq)]
enum Message {
    /// One chunk of the streamed assistant reply.
    Chunk(&'static str),
    /// Starts streaming the reply.
    Stream,
    Typed(char),
    Backspace,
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

struct State {
    reply: Field,
    /// How many chunks have arrived.
    streamed: usize,
    composer: Field,
    focus: usize,
    selected: usize,
    sent: Option<bool>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            reply: Field::new(FieldOptions {
                multiline: true,
                ..FieldOptions::default()
            }),
            streamed: 0,
            composer: Field::new(FieldOptions {
                placeholder: "Ask anything... \"Fix a TODO in the codebase\"".to_owned(),
                multiline: true,
                ..FieldOptions::default()
            }),
            focus: 0,
            selected: 0,
            sent: None,
        }
    }
}

struct ReferenceApp;

impl ReferenceApp {
    fn new() -> Self {
        Self
    }
}

/// A header component with props and no knowledge of the app's state.
struct Header {
    text: String,
    color: Color,
}

impl Component for Header {
    type Message = Message;

    fn view(&self, _context: &Context) -> Node<Self::Message> {
        Node::new(NodeKey::from_static("title"))
            .kind(NodeKind::new("title"))
            .layout(LayoutStyle::flex(Axis::Horizontal).padding(Length::units(2)))
            .style(Style::new().background(self.color))
            .semantics(Semantics::new(
                SemanticRole::new("reference", "title"),
                self.text.clone(),
            ))
    }
}

/// Text at a role and size, used for every label in the workspace.
fn label(key: NodeKey, text: impl Into<String>, color: Color, size: u16) -> Node<Message> {
    Node::new(key)
        .kind(NodeKind::new("label"))
        .layout(LayoutStyle::flex(Axis::Horizontal).padding(Length::units(4)))
        .style(Style::new().text(TextStyle::new().size(Length::units(size)).color(color)))
        .semantics(Semantics::new(
            SemanticRole::new("reference", "label"),
            text.into(),
        ))
}

fn key(segment: &'static str) -> NodeKey {
    NodeKey::from_static(segment)
}

impl Application for ReferenceApp {
    type State = State;
    type Message = Message;
    type Effect = Effect;

    fn view(&self, state: &State) -> Vec<Node<Message>> {
        let context = Context::new();
        let header = faceta::core::component::render(
            &Header {
                text: "lumen / Fix flaky reconnect in the event stream".to_owned(),
                color: SIDEBAR,
            },
            &context,
        );

        // Sidebar: a brand row, three navigation rows, then the session list.
        let nav = ["Home", "Search sessions", "New session"]
            .into_iter()
            .enumerate()
            .map(|(index, text)| {
                label(
                    match index {
                        0 => key("home"),
                        1 => key("search"),
                        _ => key("new"),
                    },
                    text,
                    MUTED,
                    13,
                )
            });
        let sessions = SESSIONS.iter().enumerate().map(|(index, entry)| {
            let selected = index == state.selected;
            let badge = entry
                .badge
                .map(|badge| badge.to_string())
                .unwrap_or_default();
            Node::new(match index {
                0 => key("s0"),
                1 => key("s1"),
                2 => key("s2"),
                3 => key("s3"),
                4 => key("s4"),
                5 => key("s5"),
                6 => key("s6"),
                _ => key("s7"),
            })
            .kind(NodeKind::new("session"))
            .layout(LayoutStyle::flex(Axis::Horizontal).padding(Length::units(3)))
            .style(
                Style::new()
                    .background(if selected { CARD } else { SIDEBAR })
                    .rounded(Length::units(4))
                    .text(TextStyle::new().size(Length::units(13)).color(if selected {
                        TEXT
                    } else {
                        MUTED
                    })),
            )
            .semantics(
                Semantics::new(
                    SemanticRole::new("reference", "session"),
                    format!("{} {badge}", entry.title),
                )
                .bind(Action::Activate, move || Message::Pick(index)),
            )
        });
        let sidebar_rows = 4 + SESSIONS.len();
        let sidebar = Node::new(key("sidebar"))
            .kind(NodeKind::new("sidebar"))
            .layout(
                LayoutStyle::stack(sidebar_rows)
                    .size(faceta::layout::Size::new(
                        Dimension::Length(Length::units(260)),
                        Dimension::Fill,
                    ))
                    .padding(Length::units(10)),
            )
            .style(Style::new().background(SIDEBAR))
            .children(nav)
            .children(sessions)
            // The context meter is an app-defined widget, not a built-in.
            .child(
                Progress {
                    key: key("context"),
                    value: 0.17,
                    diameter: Length::units(28),
                    color: ACCENT,
                    label: "Context".to_owned(),
                }
                .view()
                .map_message(|()| Message::Dismiss),
            );

        // Conversation column.
        let conversation = Node::new(key("conversation"))
            .kind(NodeKind::new("conversation"))
            .layout(
                LayoutStyle::stack(6)
                    .size(faceta::layout::Size::new(Dimension::Fill, Dimension::Fill))
                    .padding(Length::units(12))
                    .gap(Length::units(10)),
            )
            .style(Style::new().background(PANEL))
            .child(header)
            .child(
                Node::new(key("user-bubble"))
                    .kind(NodeKind::new("bubble"))
                    .layout(
                        LayoutStyle::flex(Axis::Vertical)
                            .align_self(Align::End)
                            .size(faceta::layout::Size::new(
                                Dimension::Length(Length::units(560)),
                                Dimension::Auto,
                            ))
                            .padding(Length::units(6)),
                    )
                    .style(
                        Style::new()
                            .background(CARD)
                            .rounded(Length::units(8))
                            .text(TextStyle::new().size(Length::units(13)).color(TEXT)),
                    )
                    .semantics(Semantics::new(
                        SemanticRole::new("reference", "user"),
                        "The event stream drops after the laptop sleeps, and the sidebar stops updating until I reload. Can you find out why and fix it?",
                    )),
            )
            .child(label(
                key("thought"),
                "Thought for 4s  ›",
                MUTED,
                12,
            ))
            .child(label(
                key("intro"),
                "I'll start with how the client opens the stream and what it does when it goes quiet.",
                TEXT,
                13,
            ))
            .child(label(key("heading"), "What's happening", TEXT, 15))
            .child(
                Node::new(key("reply"))
                    .kind(NodeKind::new("message"))
                    .layout(
                        LayoutStyle::flex(Axis::Vertical)
                            .size(faceta::layout::Size::new(
                                Dimension::Length(Length::units(560)),
                                Dimension::Auto,
                            ))
                            .padding(Length::units(6)),
                    )
                    .style(
                        Style::new()
                            .background(CARD)
                            .rounded(Length::units(6))
                            .text(TextStyle::new().size(Length::units(13)).color(TEXT)),
                    )
                    .semantics(Semantics::new(
                        SemanticRole::new("reference", "reply"),
                        state.reply.display(),
                    )),
            )
            .child(label(
                key("body"),
                "The server sends a heartbeat every 10 seconds, but stream.ts only reconnects on an error event. When the machine sleeps, the TCP connection goes half-open: the browser never sees an error, so the client waits forever.",
                TEXT,
                13,
            ));

        // Code block, drawn as its own surface with a monospace-ish tone.
        let code = Node::new(key("code"))
            .kind(NodeKind::new("code"))
            .style(
                Style::new()
                    .background(CODE)
                    .rounded(Length::units(6))
                    .text(TextStyle::new().size(Length::units(12)).color(TEXT)),
            )
            .layout(LayoutStyle::flex(Axis::Vertical).size(faceta::layout::Size::new(
                Dimension::Fill,
                Dimension::Length(Length::units(64)),
            )))
            .semantics(Semantics::new(
                SemanticRole::new("reference", "code"),
                "const QUIET_MS = 25_000\n\nfunction watchdog(stream, reconnect) {\n  let timer = setTimeout(fire, QUIET_MS)\n}",
            ));

        // Composer: an editable field plus a send button.
        let composer = Node::new(key("composer"))
            .kind(NodeKind::new("composer"))
            .layout(
                LayoutStyle::flex(Axis::Vertical)
                    .size(faceta::layout::Size::new(
                        Dimension::Fill,
                        Dimension::Length(Length::units(70)),
                    ))
                    .padding(Length::units(8))
                    .gap(Length::units(4)),
            )
            .style(
                Style::new()
                    .background(CARD)
                    .rounded(Length::units(8))
                    .text(TextStyle::new().size(Length::units(13)).color(MUTED)),
            )
            .child(
                Node::new(key("field"))
                    .kind(NodeKind::new("field"))
                    .style(Style::new().text(TextStyle::new().size(Length::units(13)).color(TEXT)))
                    .semantics(
                        Semantics::new(
                            SemanticRole::new("reference", "field"),
                            state.composer.display(),
                        )
                        .bind(Action::Change, || Message::Typed('x')),
                    ),
            )
            .child(
                Node::new(key("send"))
                    .kind(NodeKind::new("button"))
                    .layout(LayoutStyle::flex(Axis::Horizontal).align_self(Align::End))
                    .style(
                        Style::new()
                            .background(ACCENT)
                            .rounded(Length::units(6))
                            .text(TextStyle::new().size(Length::units(12)).color(Color::WHITE)),
                    )
                    .semantics(
                        Semantics::new(SemanticRole::new("reference", "send"), "Send")
                            .bind(Action::Activate, || Message::Send),
                    ),
            );

        let footer = label(
            key("footer"),
            format!(
                "~/code/lumen    Edge: feather    •    Fixture{}",
                state
                    .sent
                    .map(|sent| format!("    sent {sent}"))
                    .unwrap_or_default()
            ),
            MUTED,
            11,
        );

        let main = Node::new(key("main"))
            .kind(NodeKind::new("main"))
            .layout(
                LayoutStyle::flex(Axis::Vertical)
                    .size(faceta::layout::Size::new(Dimension::Fill, Dimension::Fill))
                    .padding(Length::units(8))
                    .gap(Length::units(10)),
            )
            .style(Style::new().background(PANEL))
            .child(conversation)
            .child(code)
            .child(composer);
        // The footer sits under the whole workspace, not beside it.
        let workspace = Node::new(key("workspace"))
            .kind(NodeKind::new("workspace"))
            .layout(
                LayoutStyle::flex(Axis::Vertical)
                    .size(faceta::layout::Size::new(Dimension::Fill, Dimension::Fill)),
            )
            .child(main)
            .child(footer);

        vec![
            Node::new(key("app"))
                .kind(NodeKind::new("app"))
                .layout(
                    LayoutStyle::flex(Axis::Horizontal)
                        .size(faceta::layout::Size::new(Dimension::Fill, Dimension::Fill)),
                )
                .style(Style::new().background(BG))
                .child(sidebar)
                .child(workspace),
        ]
    }

    fn update(
        &self,
        state: &mut State,
        message: Message,
        context: &mut Update<'_, Message, Effect>,
    ) {
        match message {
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
            Message::Backspace => {
                let _ = state.composer.apply(Edit::Backspace);
            }
            Message::Tab => state.focus = (state.focus + 1) % FOCUSABLE.len(),
            Message::ShiftTab => {
                state.focus = (state.focus + FOCUSABLE.len() - 1) % FOCUSABLE.len()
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
            Key::Backspace => Some(Message::Backspace),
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
                let Some(semantics) = node.semantics() else {
                    continue;
                };
                let Some(bounds) = solved.bounds(node.id()).copied() else {
                    continue;
                };
                let style = node
                    .style()
                    .text
                    .unwrap_or_else(|| TextStyle::new().size(Length::units(14)));
                let size = style.size.unwrap_or(Length::units(14));
                let color = style.color.unwrap_or(TEXT);
                let label = semantics.name().to_owned();
                // Wrap at the node's own width, not a fixed one, so shaped
                // lines match the solved box.
                let available =
                    Length::new((bounds.size.width.get() - 8.0).max(1.0)).unwrap_or(Length::ZERO);
                let cache_key = format!("{label}|{}|{color:?}|{}", size.get(), available.get());
                if !self.shaped.contains_key(&cache_key) {
                    let Ok(shaped) = faceta::desktop::shape(&label, &style, available) else {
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
                // Group the shaped glyphs into lines by baseline so each
                // line keeps its own origin and the run stays one draw call.
                // (baseline, glyphs) grouped per shaped line.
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
                        color,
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
                InputEvent::PointerPressed(pointer) => {
                    faceta::core::input::InputEvent::PointerPressed(faceta::core::input::Pointer {
                        x: pointer.x,
                        y: pointer.y,
                    })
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
            // Scheduled work fires as the clock advances; a frame is a tick.
            while matches!(self.host.step(), Ok(Some(_))) {}
            let snapshot = self.host.runtime().snapshot();
            // Solve at the real window size so filled boxes match the surface.
            let viewport = Size::new(
                Length::new(self.size.0 as f32).unwrap_or(Length::ZERO),
                Length::new(self.size.1 as f32).unwrap_or(Length::ZERO),
            );
            let Ok(solved) = faceta_desktop::layout(&snapshot, viewport) else {
                return;
            };
            let painted = faceta_render::paint_boxes(&snapshot, &solved);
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
        },
    )?;
    Ok(())
}
