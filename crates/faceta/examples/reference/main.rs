//! A reference application written only with the public facade.
//!
//! It mirrors `Chat.html`: a session sidebar, a centered conversation, a
//! composer with icon buttons, and a footer. The same definition runs on every
//! host:
//!
//! ```sh
//! # Headless: prints the inspected tree and exits.
//! cargo run -p faceta --features components,headless,inspect --example reference_app
//!
//! # Terminal: interactive cells, `Ctrl+C` to quit.
//! cargo run -p faceta --features components,headless,inspect,terminal --example reference_app -- terminal
//!
//! # Native window: Vello + wgpu.
//! cargo run -p faceta --features components,headless,inspect,desktop --example reference_app -- native
//! ```

use std::{error::Error, time::Duration};

#[cfg(feature = "desktop")]
mod icons;
mod markdown;
mod palette;
#[cfg(feature = "terminal")]
mod terminal;

use palette::{ACC, BG, HOVER, LINE, MUTE, PANEL, SIDE, TEXT, USER};

use faceta::{
    core::{
        identity::NodeKey,
        runtime::{
            Application, Command, Completion, Limits, OperationId, Payload, Pending, Update,
        },
        text::{Edit, Field, FieldOptions},
        view::{Action, Node, NodeKind, SemanticRole, Semantics},
    },
    headless::Headless,
    inspect::{Options, summary, tree},
    layout::{Align, Axis, Dimension, Distribution, Flow, LayoutStyle, Length, Size},
    style::{Color, Style, TextStyle, Weight},
    style::{Easing, Property, Transition, Transitions},
};

/// The models the header menu offers.
const MODELS: [&str; 3] = ["Claude Sonnet", "Claude Opus", "Claude Haiku"];

/// The themes the header menu offers.
const THEMES: [&str; 5] = ["System", "Light", "Dark", "Sunset", "Forest"];

/// The starter prompts shown on the welcome screen.
const PROMPTS: [(&str, &str); 4] = [
    ("Explain a concept", "like I am new to it"),
    ("Write some code", "a debounce function"),
    ("Make a plan", "for a side project"),
    ("Show Python", "a Fibonacci generator"),
];

/// The simulated reply to `gf`, as Chat.html's markdown would render it.
const PYTHON_REPLY: &str = "Here is the same idea in Python:\n\n```python\ndef fib(n):\n    a, b = 0, 1\n    for _ in range(n):\n        yield a\n        a, b = b, a + b\n\nprint(list(fib(10)))  # [0, 1, 1, 2, 3, 5, 8, 13, 21, 34]\n```\n\nA generator keeps memory use constant, no matter how large `n` gets.";

/// The reply to any other prompt.
const STREAMED_REPLY: &str = "Sure. Here is a quick overview.\n\n### Key ideas\n\n- **Start small.** Ship the simplest version first.\n- **Measure.** Decide what \"better\" means before you change anything.\n- **Iterate.** Small, frequent changes beat big rewrites.";

#[derive(Clone, Debug, PartialEq)]
enum Message {
    /// Toggles the model menu.
    ToggleModel,
    CloseMenus,
    Copy(String),
    Feedback(usize, usize, bool),
    ClearNotice(u64),
    Stream(u64),
    /// Advances running transitions by one frame.
    Tick,
    /// Toggles the theme menu.
    ToggleTheme,
    /// Chooses a model by name.
    ChooseModel(&'static str),
    /// Chooses a theme by name.
    ChooseTheme(&'static str),
    /// An edit command for the composer.
    Edit(Edit),
    Paste(String),
    /// The presenter reports a new viewport size.
    #[cfg(any(feature = "desktop", feature = "terminal"))]
    Resized {
        width: f32,
        height: f32,
    },
    Send,
    Pick(usize),
    Dismiss,
    /// Collapses or reopens the sidebar.
    ToggleSidebar,
    /// Starts an empty conversation.
    NewChat,
    /// Selects a starter prompt.
    Chip(usize),
    /// Attaches a file in the composer.
    Attach,
    /// Records voice input in the composer.
    Mic,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Effect {
    Copy(String),
}

/// One seeded conversation from the sidebar.
struct Seed {
    title: &'static str,
    prompt: &'static str,
    reply: &'static str,
}

const SEEDS: [Seed; 1] = [Seed {
    title: "gf",
    prompt: "gf",
    reply: PYTHON_REPLY,
}];

/// One conversation in the sidebar.
#[derive(Clone, Debug)]
struct Conversation {
    title: String,
    messages: Vec<(bool, String)>,
}

/// A paced reply belongs to one conversation and one message slot.
struct ReplyStream {
    id: u64,
    conversation: usize,
    message: usize,
    reply: &'static str,
    offset: usize,
}

const TOKEN_STEP: Duration = Duration::from_millis(48);

/// Durations of the enter animations, mirroring `rise` and `slideIn`.
const ENTER: Duration = Duration::from_millis(400);
const SLIDE: Duration = Duration::from_millis(350);
/// How long a newly streamed chunk stays faded.
#[cfg(feature = "desktop")]
const TOKEN_FADE: Duration = Duration::from_millis(160);
const FRAME: Duration = Duration::from_millis(16);

struct State {
    /// Running enter transitions, keyed by the node they belong to.
    motion: std::collections::BTreeMap<String, Transitions>,
    stream: Option<ReplyStream>,
    feedback: std::collections::BTreeMap<(usize, usize), bool>,
    notice: Option<&'static str>,
    notice_id: u64,
    stream_id: u64,
    /// Whether a frame tick is already scheduled.
    ticks: bool,
    /// Whether the model menu is open.
    model_menu: bool,
    /// Whether the theme menu is open.
    theme_menu: bool,
    /// Selected model name.
    model: &'static str,
    /// Selected theme name.
    theme: &'static str,
    /// Thread scroll offset in logical units.
    scroll: f32,
    /// Composer text and caret.
    composer: Field,
    /// Index of the open conversation.
    selected: usize,
    /// Whether the sidebar is visible.
    sidebar: bool,
    /// Whether the context ring is shown beside the user row.
    ///
    /// Chat.html has no ring, so it is off unless the preview asks for it.
    context: bool,
    /// Seeded conversations, the current one first.
    conversations: Vec<Conversation>,
    /// Whether the welcome screen is showing.
    welcome: bool,
    /// Logical width reported by the presenter, which chooses the layout.
    viewport_width: f32,
}

impl Default for State {
    fn default() -> Self {
        let conversations = SEEDS
            .iter()
            .map(|seed| Conversation {
                title: seed.title.to_owned(),
                messages: vec![
                    (true, seed.prompt.to_owned()),
                    (false, seed.reply.to_owned()),
                ],
            })
            .collect();
        Self {
            motion: Default::default(),
            stream: None,
            feedback: Default::default(),
            notice: None,
            notice_id: 0,
            stream_id: 0,
            ticks: false,
            model_menu: false,
            theme_menu: false,
            model: "Claude Sonnet",
            theme: "System",
            scroll: 0.0,
            composer: Field::new(FieldOptions {
                placeholder: "Message Claude".to_owned(),
                multiline: true,
                ..FieldOptions::default()
            }),
            selected: 0,
            sidebar: true,
            context: false,
            conversations,
            welcome: false,
            viewport_width: WIDE,
        }
    }
}

impl State {
    fn notice(&mut self, text: &'static str, context: &mut Update<'_, Message, Effect>) {
        self.notice_id = self.notice_id.wrapping_add(1);
        self.notice = Some(text);
        let _ = context.schedule(
            Duration::from_millis(1500),
            Message::ClearNotice(self.notice_id),
        );
    }

    fn begin_reply(&mut self, prompt: String, context: &mut Update<'_, Message, Effect>) {
        let reply = if prompt.contains("Python") || prompt.trim() == "gf" {
            PYTHON_REPLY
        } else {
            STREAMED_REPLY
        };
        let Some(current) = self.conversations.get_mut(self.selected) else {
            return;
        };
        if current.title == "New chat" {
            current.title = prompt.chars().take(40).collect();
        }
        current.messages.push((true, prompt));
        let message = current.messages.len();
        current.messages.push((false, String::new()));
        self.stream_id = self.stream_id.wrapping_add(1);
        if context
            .schedule(Duration::from_millis(300), Message::Stream(self.stream_id))
            .is_ok()
        {
            self.stream = Some(ReplyStream {
                id: self.stream_id,
                conversation: self.selected,
                message,
                reply,
                offset: 0,
            });
        } else if let Some((_, text)) = current.messages.get_mut(message) {
            text.push_str(reply);
        }
        self.welcome = false;
        self.composer.set_value("");
    }

    fn stream_next(&mut self, id: u64, context: &mut Update<'_, Message, Effect>) {
        let Some(mut stream) = self.stream.take() else {
            return;
        };
        if stream.id != id {
            self.stream = Some(stream);
            return;
        }
        let Some((_, text)) = self
            .conversations
            .get_mut(stream.conversation)
            .and_then(|chat| chat.messages.get_mut(stream.message))
        else {
            return;
        };
        let Some(rest) = stream.reply.get(stream.offset..) else {
            return;
        };
        // Move only at UTF-8 boundaries, even in a non-ASCII reply.
        let count = rest
            .char_indices()
            .nth(5)
            .map_or(rest.len(), |(index, _)| index);
        stream.offset += count;
        if let Some(chunk) = rest.get(..count) {
            text.push_str(chunk);
        }
        let finished = stream.offset >= stream.reply.len();
        if finished {
            self.stream = None;
        } else if context.schedule(TOKEN_STEP, Message::Stream(id)).is_ok() {
            self.stream = Some(stream);
        } else if let Some(tail) = stream.reply.get(stream.offset..) {
            text.push_str(tail);
        }
        self.tick(context);
    }

    /// Starts an enter transition for a key, unless one is already running
    /// or finished.
    fn enter(&mut self, name: String, transition: Transition) {
        if self.motion.contains_key(&name) {
            return;
        }
        let mut set = Transitions::new();
        set.start(&transition, 0.0, 1.0);
        self.motion.insert(name, set);
    }

    /// Keeps one frame tick scheduled while something is animating.
    fn tick(&mut self, context: &mut Update<'_, Message, Effect>) {
        if self.ticks || self.motion.is_empty() {
            return;
        }
        if context.schedule(FRAME, Message::Tick).is_ok() {
            self.ticks = true;
        }
    }

    /// Advances every running transition by the frame delta.
    fn advance_motion(&mut self, delta: Duration) {
        for set in self.motion.values_mut() {
            set.advance(delta);
        }
        self.motion.retain(|_, set| !set.is_settled());
    }

    /// Returns how far an enter animation has progressed, or 1 when it is
    /// finished or never started.
    fn progress(&self, name: &str, property: Property) -> f32 {
        self.motion
            .get(name)
            .and_then(|set| set.value(property))
            .unwrap_or(1.0)
    }

    /// The open conversation.
    fn current(&self) -> Option<&Conversation> {
        self.conversations.get(self.selected)
    }

    /// Opens a conversation, or the welcome screen when it has no messages.
    fn open(&mut self, index: usize) {
        self.selected = index;
        self.enter(
            format!("thread-{index}"),
            Transition::new(Property::Offset, ENTER).easing(Easing::EaseOut),
        );
        for row in 0..self.conversations.len() {
            self.enter(
                format!("session-{row}"),
                Transition::new(Property::Offset, SLIDE).easing(Easing::EaseOut),
            );
        }
        self.welcome = self
            .conversations
            .get(index)
            .is_none_or(|conversation| conversation.messages.is_empty());
        self.scroll = 0.0;
    }

    /// Starts an empty conversation at the top of the list.
    fn new_chat(&mut self) {
        self.feedback = std::mem::take(&mut self.feedback)
            .into_iter()
            .map(|((chat, reply), value)| ((chat + 1, reply), value))
            .collect();
        self.conversations.insert(
            0,
            Conversation {
                title: "New chat".to_owned(),
                messages: Vec::new(),
            },
        );
        self.open(0);
    }
}

struct ReferenceApp {
    theme: faceta::style::Theme,
}

impl ReferenceApp {
    fn new() -> Self {
        Self {
            theme: faceta::style::Theme::dark(),
        }
    }
}

/// A viewport at least this wide uses the side-by-side layout, matching the
/// CSS media query at 760 units.
const WIDE: f32 = 1400.0;

/// A static node key.
fn key(segment: &'static str) -> NodeKey {
    NodeKey::from_static(segment)
}

/// A stable key for a session row by index.
fn session_key(index: usize) -> NodeKey {
    indexed_key("s", index)
}

fn indexed_key(prefix: &str, index: usize) -> NodeKey {
    format!("{prefix}{index}")
        .parse()
        .unwrap_or_else(|_| key("item"))
}

/// Pushes children to both edges of a row.
fn spread(mut layout: LayoutStyle) -> LayoutStyle {
    if let Flow::Flex(flex) = &mut layout.flow {
        flex.distribute = Distribution::SpaceBetween;
    }
    layout
}

/// Wraps parsed markdown blocks in one keyed container.
fn markdown_container(root: &'static str, blocks: Vec<markdown::Block>) -> Node<Message> {
    Node::new(key(root))
        .kind(NodeKind::new("markdown"))
        .layout(LayoutStyle::flex(Axis::Vertical).size(Size::new(Dimension::Fill, Dimension::Auto)))
        .children(markdown::render(&blocks))
}

/// A square icon button, 36 units across unless a size is given.
fn icon_button(
    name: &'static str,
    label: &'static str,
    enabled: bool,
    size: Length,
    message: Message,
) -> Node<Message> {
    // The icon itself is drawn by the presenter as a shape; the component
    // supplies the hit area, the accessible name, and the action.
    faceta::components::IconButton::new(key(name), label, message)
        .size(size)
        .disabled(!enabled)
        .view(&faceta::style::Theme::dark())
}

/// A menu entry: a label and an optional description.
fn menu_entry(
    name: NodeKey,
    label: &str,
    detail: Option<&str>,
    selected: bool,
    message: Message,
) -> Node<Message> {
    // The dot marks the current choice; the entry itself is the component.
    let mut entry = faceta::components::MenuItem::new(name, label, message).selected(selected);
    if let Some(detail) = detail {
        entry = entry.detail(detail);
    } else {
        entry = entry.leading(
            Node::new(key("dot"))
                .kind(NodeKind::new("dot"))
                .layout(LayoutStyle::flex(Axis::Horizontal).size(Size::new(
                    Dimension::Length(Length::units(16)),
                    Dimension::Length(Length::units(16)),
                )))
                .style(
                    Style::new()
                        .background(if selected { ACC } else { MUTE })
                        .rounded(Length::units(8)),
                ),
        );
    }
    entry.view(&faceta::style::Theme::dark())
}

/// A floating menu panel.
fn menu_panel(name: NodeKey, width: Length, items: Vec<Node<Message>>) -> Node<Message> {
    // The panel keeps the app's own chrome (panel fill, 16-unit radius, shadow);
    // the entries inside it are components.
    Node::new(name)
        .kind(NodeKind::new("menu"))
        .semantics(
            Semantics::new(SemanticRole::new("chat", "menu"), "")
                .bind(Action::Dismiss, || Message::CloseMenus),
        )
        .layout(
            LayoutStyle::flex(Axis::Vertical)
                .size(Size::new(Dimension::Length(width), Dimension::Auto))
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
        .children(items)
}

impl Application for ReferenceApp {
    type State = State;
    type Message = Message;
    type Effect = Effect;

    fn view(&self, state: &State) -> Vec<Node<Message>> {
        // Measurements follow Chat.html: a 268-unit sidebar, a 760-unit
        // thread, and a composer with a 28-unit radius.
        let icon = |name: &'static str, label: &'static str, message: Message| {
            icon_button(name, label, true, Length::units(36), message)
        };
        let side_top = Node::new(key("side-top"))
            .kind(NodeKind::new("row"))
            .layout(spread(LayoutStyle::flex(Axis::Horizontal).size(Size::new(
                Dimension::Fill,
                Dimension::Length(Length::units(36)),
            ))))
            .child(icon("collapse", "Close sidebar", Message::ToggleSidebar))
            .child(icon("compose", "New chat", Message::NewChat));

        let new_chat = Node::new(key("new-chat"))
            .kind(NodeKind::new("new-chat"))
            .layout(
                LayoutStyle::flex(Axis::Horizontal)
                    .size(Size::new(Dimension::Fill, Dimension::Auto))
                    .min_size(Size::new(
                        Dimension::Auto,
                        Dimension::Length(Length::units(42)),
                    ))
                    .padding_sides(faceta::style::Insets::new(
                        Length::units(9),
                        Length::units(12),
                        Length::units(9),
                        Length::units(40),
                    )),
            )
            .style(
                Style::new().rounded(Length::units(12)).text(
                    TextStyle::new()
                        .size(Length::new(14.5).unwrap_or(Length::units(14)))
                        .wrap(faceta::style::Wrap::None)
                        .overflow(faceta::style::TextOverflow::Ellipsis)
                        .color(TEXT),
                ),
            )
            .semantics(
                Semantics::new(SemanticRole::new("chat", "new-chat"), "New chat")
                    .bind(Action::Activate, || Message::NewChat),
            );

        // Only conversations with messages are listed, like `render()`.
        let sessions: Vec<Node<Message>> = state
            .conversations
            .iter()
            .enumerate()
            .filter(|(_, conversation)| !conversation.messages.is_empty())
            .map(|(index, conversation)| {
                let selected = index == state.selected;
                // `slideIn`: each row starts 10 units left and transparent.
                let progress = state.progress(&format!("session-{index}"), Property::Offset);
                let slide = (1.0 - progress) * 10.0;
                // One line per row, shortened with an ellipsis like
                // `.item span`, so a long title never grows into its
                // neighbour.
                let mut layout = LayoutStyle::flex(Axis::Horizontal)
                    .size(Size::new(Dimension::Fill, Dimension::Auto))
                    .padding_sides(faceta::style::Insets::new(
                        Length::units(8),
                        Length::units(12),
                        Length::units(8),
                        Length::units(12),
                    ))
                    .gap(Length::units(6));
                layout.margin.left = Length::new(slide).unwrap_or(Length::ZERO);
                Node::new(session_key(index))
                    .kind(NodeKind::new("session"))
                    .layout(layout)
                    .style(
                        Style::new()
                            .opacity(progress.max(0.05))
                            .unwrap_or_default()
                            .background(if selected { HOVER } else { SIDE })
                            .rounded(Length::units(10))
                            .text(
                                TextStyle::new()
                                    .size(Length::units(14))
                                    .wrap(faceta::style::Wrap::None)
                                    .color(TEXT),
                            ),
                    )
                    .semantics(
                        Semantics::new(
                            SemanticRole::new("chat", "session"),
                            conversation.title.clone(),
                        )
                        .bind(Action::Activate, move || Message::Pick(index)),
                    )
                    .child(
                        // `.del`: a 26-unit button that is only visible on hover.
                        Node::new(key("del"))
                            .kind(NodeKind::new("delete"))
                            .layout(
                                LayoutStyle::flex(Axis::Horizontal)
                                    .size(Size::new(
                                        Dimension::Length(Length::units(26)),
                                        Dimension::Length(Length::units(26)),
                                    ))
                                    .shrink(0),
                            )
                            .style(Style::new().rounded(Length::units(8)))
                            .semantics(
                                Semantics::new(SemanticRole::new("chat", "delete"), "Delete chat")
                                    .bind(Action::Activate, move || Message::Pick(index)),
                            ),
                    )
            })
            .collect();

        let list = Node::new(key("list"))
            .kind(NodeKind::new("list"))
            .layout(LayoutStyle {
                // `#list{margin-top:10px}`.
                margin: faceta::style::Insets::new(
                    Length::units(10),
                    Length::ZERO,
                    Length::ZERO,
                    Length::ZERO,
                ),
                ..LayoutStyle::flex(Axis::Vertical)
                    .size(Size::new(Dimension::Fill, Dimension::Fill))
                    .grow(1)
            })
            .style(Style::new().overflow_hidden())
            .child(
                Node::new(key("group"))
                    .kind(NodeKind::new("group"))
                    .layout(
                        LayoutStyle::flex(Axis::Horizontal)
                            .size(Size::new(Dimension::Fill, Dimension::Auto))
                            .padding_sides(faceta::style::Insets::new(
                                Length::units(12),
                                Length::units(12),
                                Length::units(6),
                                Length::units(12),
                            )),
                    )
                    .style(
                        Style::new().text(
                            TextStyle::new()
                                .size(Length::units(12))
                                .weight(Weight::Medium)
                                .line_height(Length::units(20))
                                .color(MUTE),
                        ),
                    )
                    .semantics(Semantics::new(SemanticRole::new("chat", "group"), "Recent")),
            )
            .children(sessions);

        // `.me` sits at the bottom: a top border, the avatar, and the name.
        let mut me = Node::new(key("me"))
            .kind(NodeKind::new("me"))
            .layout(
                LayoutStyle::flex(Axis::Horizontal)
                    .size(Size::new(Dimension::Fill, Dimension::Auto))
                    .padding(Length::units(10))
                    .gap(Length::units(10)),
            )
            .style(
                Style::new()
                    .border(faceta::style::Border::sides(
                        faceta::style::Insets::new(
                            Length::units(1),
                            Length::ZERO,
                            Length::ZERO,
                            Length::ZERO,
                        ),
                        LINE,
                    ))
                    .text(TextStyle::new().size(Length::units(14)).color(TEXT)),
            )
            .child(
                faceta::components::Avatar::new(key("avatar"), "Y")
                    .diameter(Length::units(30))
                    .view(&self.theme),
            )
            .child(
                Node::new(key("name"))
                    .kind(NodeKind::new("name"))
                    .layout(
                        LayoutStyle::flex(Axis::Horizontal)
                            .size(Size::new(Dimension::Fill, Dimension::Auto))
                            .grow(1),
                    )
                    .style(Style::new().text(TextStyle::new().size(Length::units(14)).color(TEXT)))
                    .semantics(Semantics::new(SemanticRole::new("chat", "name"), "You")),
            );
        // The context ring is a preview extra: Chat.html has no ring, so it
        // only appears when the preview asks for it.
        if state.context {
            me = me.child(
                faceta::components::ProgressRing::new(key("context"), 0.17, "Context")
                    .diameter(Length::units(20))
                    .view(&self.theme),
            );
        }

        // Below 760 units the sidebar overlays the thread instead of
        // shrinking it, like the CSS media query.
        let narrow = state.viewport_width < 760.0;
        let show_sidebar = state.sidebar;
        let sidebar = |narrow: bool| {
            let mut node = Node::new(key("sidebar"))
                .kind(NodeKind::new("sidebar"))
                .layout(
                    LayoutStyle::flex(Axis::Vertical)
                        .size(Size::new(
                            Dimension::Length(Length::units(268)),
                            Dimension::Fill,
                        ))
                        .padding_sides(faceta::style::Insets::new(
                            Length::units(10),
                            Length::units(11),
                            Length::units(10),
                            Length::units(10),
                        ))
                        .shrink(0),
                )
                .style(
                    Style::new()
                        .background(SIDE)
                        .border(faceta::style::Border::sides(
                            faceta::style::Insets::new(
                                Length::ZERO,
                                Length::units(1),
                                Length::ZERO,
                                Length::ZERO,
                            ),
                            LINE,
                        )),
                )
                .child(side_top)
                .child(new_chat)
                .child(list)
                .child(me);
            // In the narrow layout `#side` is fixed over the thread.
            if narrow {
                node = node.layout(
                    LayoutStyle::flex(Axis::Vertical)
                        .size(Size::new(
                            Dimension::Length(Length::units(268)),
                            Dimension::Fill,
                        ))
                        .padding_sides(faceta::style::Insets::new(
                            Length::units(10),
                            Length::units(11),
                            Length::units(10),
                            Length::units(10),
                        ))
                        .shrink(0)
                        .absolute(faceta::style::Insets::new(
                            Some(Length::ZERO),
                            None,
                            Some(Length::ZERO),
                            Some(Length::ZERO),
                        )),
                );
            }
            node
        };

        // The thread is centered at 760 units, as
        // `#thread{max-width:760px;margin:0 auto}`.
        let mut thread = Node::new(key("thread"))
            .kind(NodeKind::new("thread"))
            .layout(
                LayoutStyle::flex(Axis::Vertical)
                    .size(Size::new(Dimension::Fill, Dimension::Auto))
                    .max_size(Size::new(
                        Dimension::Length(Length::units(760)),
                        Dimension::Auto,
                    ))
                    .align_self(Align::Center)
                    .shrink(0)
                    .padding_sides(faceta::style::Insets::new(
                        Length::units(12),
                        Length::units(20),
                        Length::units(30),
                        Length::units(20),
                    )),
            );
        if let Some(conversation) = state.current().filter(|_| !state.welcome) {
            for (index, (from_user, text)) in conversation.messages.iter().enumerate() {
                let streaming = state
                    .stream
                    .as_ref()
                    .is_some_and(|s| s.conversation == state.selected && s.message == index);
                if *from_user {
                    thread = thread.child(
                        Node::new(indexed_key("user", index))
                            .kind(NodeKind::new("bubble"))
                            .layout(LayoutStyle {
                                margin: faceta::style::Insets::new(
                                    Length::units(22),
                                    Length::ZERO,
                                    Length::units(22),
                                    Length::ZERO,
                                ),
                                ..LayoutStyle::flex(Axis::Vertical)
                                    .align_self(Align::End)
                                    .size(Size::new(Dimension::Auto, Dimension::Auto))
                                    .max_size(Size::new(
                                        Dimension::Length(Length::units(560)),
                                        Dimension::Auto,
                                    ))
                                    .padding_sides(faceta::style::Insets::new(
                                        Length::units(10),
                                        Length::units(18),
                                        Length::units(10),
                                        Length::units(18),
                                    ))
                            })
                            .style(
                                Style::new()
                                    .background(USER)
                                    .rounded(Length::units(22))
                                    .text(
                                        TextStyle::new()
                                            .size(Length::units(16))
                                            .line_height(
                                                Length::new(26.4).unwrap_or(Length::units(26)),
                                            )
                                            .color(TEXT),
                                    ),
                            )
                            .semantics(Semantics::new(
                                SemanticRole::new("chat", "user"),
                                text.clone(),
                            )),
                    );
                } else {
                    thread =
                        thread.child(
                            Node::new(indexed_key("bot", index))
                                .kind(NodeKind::new("reply"))
                                .layout(LayoutStyle {
                                    margin: faceta::style::Insets::new(
                                        Length::ZERO,
                                        Length::ZERO,
                                        Length::units(22),
                                        Length::ZERO,
                                    ),
                                    ..LayoutStyle::flex(Axis::Horizontal)
                                        .size(Size::new(Dimension::Fill, Dimension::Auto))
                                        .gap(Length::units(14))
                                })
                                .child(
                                    Node::new(key("spark"))
                                        .kind(NodeKind::new("avatar"))
                                        .layout(
                                            LayoutStyle::flex(Axis::Horizontal)
                                                .size(Size::new(
                                                    Dimension::Length(Length::units(30)),
                                                    Dimension::Length(Length::units(30)),
                                                ))
                                                .shrink(0),
                                        )
                                        .style(Style::new().rounded(Length::units(15)).border(
                                            faceta::style::Border::all(Length::units(1), LINE),
                                        ))
                                        .semantics(Semantics::new(
                                            SemanticRole::new("chat", "assistant"),
                                            "Claude",
                                        )),
                                )
                                // `.body{flex:1;min-width:0}`: the column takes the
                                // rest of the row so actions stack under the text.
                                .child(
                                    Node::new(key("body"))
                                        .kind(NodeKind::new("body"))
                                        .layout(
                                            LayoutStyle::flex(Axis::Vertical)
                                                .size(Size::new(Dimension::Fill, Dimension::Auto))
                                                .grow(1)
                                                .shrink(1)
                                                .min_size(Size::new(
                                                    Dimension::Length(Length::ZERO),
                                                    Dimension::Auto,
                                                ))
                                                .gap(Length::units(2)),
                                        )
                                        .child(if streaming && text.is_empty() {
                                            Node::new(key("thinking"))
                                                .style(
                                                    Style::new().text(
                                                        TextStyle::new()
                                                            .size(Length::units(16))
                                                            .color(MUTE),
                                                    ),
                                                )
                                                .semantics(Semantics::new(
                                                    SemanticRole::new("chat", "thinking"),
                                                    "•  •  •",
                                                ))
                                        } else {
                                            markdown_container(
                                                if streaming { "stream-body" } else { "md-body" },
                                                markdown::parse(text),
                                            )
                                        })
                                        .children((!streaming).then(|| {
                                            Node::new(key("acts"))
                                                .kind(NodeKind::new("actions"))
                                                .layout(
                                                    LayoutStyle::flex(Axis::Horizontal)
                                                        .size(Size::new(
                                                            Dimension::Fill,
                                                            Dimension::Auto,
                                                        ))
                                                        .gap(Length::units(2)),
                                                )
                                                .children(
                                                    [
                                                        ("copy", "Copy"),
                                                        ("up", "Good response"),
                                                        ("down", "Bad response"),
                                                        ("re", "Regenerate"),
                                                    ]
                                                    .into_iter()
                                                    .map(|(name, label)| {
                                                        let active = matches!(name, "up" | "down")
                                                            && state
                                                                .feedback
                                                                .get(&(state.selected, index))
                                                                == Some(&(name == "up"));
                                                        let action = match name {
                                                            "copy" => Message::Copy(text.clone()),
                                                            "up" | "down" => Message::Feedback(
                                                                state.selected,
                                                                index,
                                                                name == "up",
                                                            ),
                                                            _ => Message::Dismiss,
                                                        };
                                                        icon_button(
                                                        name,
                                                        label,
                                                        true,
                                                        Length::units(30),
                                                        action,
                                                    )
                                                    .interaction(faceta::core::view::Interaction {
                                                        pressed: active,
                                                        ..faceta::core::view::Interaction::REST
                                                    })
                                                    }),
                                                )
                                        })),
                                ),
                        );
                }
            }
        }

        let scroll = Node::new(key("scroll"))
            .kind(NodeKind::new("scroll"))
            .layout(
                LayoutStyle::flex(Axis::Vertical)
                    .size(Size::new(Dimension::Fill, Dimension::Auto))
                    .min_size(Size::new(Dimension::Auto, Dimension::Length(Length::ZERO)))
                    .grow(1)
                    .scrolling(Size::new(0.0, state.scroll)),
            )
            .style(Style::new().background(BG).overflow_hidden())
            .child(thread);

        // `#welcome` overlays the thread: a heading and the prompt chips.
        let welcome = Node::new(key("welcome"))
            .kind(NodeKind::new("welcome"))
            .layout(
                LayoutStyle::flex(Axis::Vertical)
                    .size(Size::new(Dimension::Fill, Dimension::Fill))
                    .padding(Length::units(20))
                    .gap(Length::units(22))
                    .absolute(faceta::style::Insets::new(
                        Some(Length::ZERO),
                        Some(Length::ZERO),
                        Some(Length::ZERO),
                        Some(Length::ZERO),
                    )),
            )
            .style(Style::new())
            .child(
                Node::new(key("welcome-title"))
                    .kind(NodeKind::new("heading"))
                    .layout(
                        LayoutStyle::flex(Axis::Horizontal)
                            .align_self(Align::Center)
                            .size(Size::new(Dimension::Auto, Dimension::Auto)),
                    )
                    .style(
                        Style::new().text(
                            TextStyle::new()
                                .size(Length::units(32))
                                .weight(Weight::Bold)
                                .color(TEXT),
                        ),
                    )
                    .semantics(Semantics::new(
                        SemanticRole::new("chat", "welcome"),
                        "What can I help with?",
                    )),
            )
            .child(
                Node::new(key("chips"))
                    .kind(NodeKind::new("chips"))
                    .layout(
                        LayoutStyle::flex(Axis::Vertical)
                            .size(Size::new(
                                Dimension::Length(Length::units(560)),
                                Dimension::Auto,
                            ))
                            .align_self(Align::Center)
                            .gap(Length::units(10)),
                    )
                    .children(PROMPTS.iter().enumerate().map(|(index, (title, hint))| {
                        Node::new(match index {
                            0 => key("chip-0"),
                            1 => key("chip-1"),
                            2 => key("chip-2"),
                            _ => key("chip-3"),
                        })
                        .kind(NodeKind::new("chip"))
                        .layout(
                            LayoutStyle::flex(Axis::Vertical)
                                .size(Size::new(Dimension::Fill, Dimension::Auto))
                                .padding(Length::units(12))
                                .gap(Length::units(2)),
                        )
                        .style(
                            Style::new()
                                .border(faceta::style::Border::all(Length::units(1), LINE))
                                .rounded(Length::units(16))
                                .text(TextStyle::new().size(Length::units(14)).color(TEXT)),
                        )
                        .semantics(
                            Semantics::new(
                                SemanticRole::new("chat", "chip"),
                                format!("{title}, {hint}"),
                            )
                            .bind(Action::Activate, move || Message::Chip(index)),
                        )
                    })),
            );

        let model_button = faceta::components::MenuButton::new(
            key("model"),
            state.model,
            state.model_menu,
            Message::ToggleModel,
        )
        .size(Size::new(
            Dimension::Length(Length::units(168)),
            Dimension::Length(Length::units(42)),
        ))
        .view(&self.theme);
        let theme_button = icon("theme", "Change theme", Message::ToggleTheme);
        let spacer = Node::new(key("spacer"))
            .kind(NodeKind::new("spacer"))
            .layout(LayoutStyle::flex(Axis::Horizontal).grow(1));
        let open_button = icon("open", "Open sidebar", Message::ToggleSidebar);

        let mut header = Node::new(key("header"))
            .kind(NodeKind::new("header"))
            .layout(
                LayoutStyle::flex(Axis::Horizontal)
                    .size(Size::new(Dimension::Fill, Dimension::Auto))
                    .padding_sides(faceta::style::Insets::new(
                        Length::units(10),
                        Length::units(12),
                        Length::units(10),
                        Length::units(12),
                    ))
                    .gap(Length::units(6)),
            )
            .style(Style::new().background(BG))
            .children((!show_sidebar).then_some(open_button))
            .child(model_button)
            .child(spacer)
            .child(theme_button);
        if state.model_menu {
            let items = MODELS
                .iter()
                .enumerate()
                .map(|(index, model)| {
                    menu_entry(
                        match index {
                            0 => key("m0"),
                            1 => key("m1"),
                            _ => key("m2"),
                        },
                        model,
                        None,
                        *model == state.model,
                        Message::ChooseModel(model),
                    )
                })
                .collect();
            header = header.child(
                Node::new(key("model-anchor"))
                    .kind(NodeKind::new("anchor"))
                    .layout(LayoutStyle::flex(Axis::Horizontal).absolute(
                        faceta::style::Insets::new(
                            Some(Length::units(52)),
                            None,
                            None,
                            Some(Length::units(12)),
                        ),
                    ))
                    .child(menu_panel(key("model-menu"), Length::units(230), items)),
            );
        }
        if state.theme_menu {
            let items = THEMES
                .iter()
                .enumerate()
                .map(|(index, theme)| {
                    menu_entry(
                        match index {
                            0 => key("t0"),
                            1 => key("t1"),
                            2 => key("t2"),
                            3 => key("t3"),
                            _ => key("t4"),
                        },
                        theme,
                        None,
                        *theme == state.theme,
                        Message::ChooseTheme(theme),
                    )
                })
                .collect();
            header = header.child(
                Node::new(key("theme-anchor"))
                    .kind(NodeKind::new("anchor"))
                    .layout(LayoutStyle::flex(Axis::Horizontal).absolute(
                        faceta::style::Insets::new(
                            Some(Length::units(52)),
                            Some(Length::units(12)),
                            None,
                            None,
                        ),
                    ))
                    .child(menu_panel(key("theme-menu"), Length::units(180), items)),
            );
        }

        // The composer: attach, the field, mic, and send in one row inside a
        // 28-unit rounded box, with the disclaimer under it.
        let field =
            faceta::components::TextInput::with_change(key("field"), &state.composer, |payload| {
                match payload {
                    Payload::Edit(edit) => Message::Edit(*edit),
                    Payload::Text(text) => Message::Paste(text.clone()),
                    _ => Message::Paste(String::new()),
                }
            })
            .on_submit(Message::Send)
            .placeholder("Message Claude")
            .multiline(true)
            .view(&self.theme)
            .layout(
                LayoutStyle::flex(Axis::Horizontal)
                    // `#in` is a 40-unit line box inside the 58-unit `#box`.
                    .size(Size::new(
                        Dimension::Fill,
                        Dimension::Length(Length::units(40)),
                    ))
                    .grow(1)
                    .padding(Length::units(6)),
            );
        let send = Node::new(key("send"))
            .kind(NodeKind::new("button"))
            .layout(
                LayoutStyle::flex(Axis::Horizontal)
                    .align_self(Align::End)
                    .size(Size::new(
                        Dimension::Length(Length::units(36)),
                        Dimension::Length(Length::units(36)),
                    ))
                    .shrink(0),
            )
            .style(
                Style::new()
                    .background(
                        if state.composer.value().is_empty() && state.stream.is_none() {
                            LINE
                        } else {
                            TEXT
                        },
                    )
                    .rounded(Length::units(18)),
            )
            .semantics(
                Semantics::new(
                    SemanticRole::new("chat", "send"),
                    if state.stream.is_some() {
                        "Stop"
                    } else {
                        "Send"
                    },
                )
                .enabled(state.stream.is_some() || !state.composer.value().is_empty())
                .bind(Action::Activate, || Message::Send),
            );
        let boxed = Node::new(key("box"))
            .kind(NodeKind::new("box"))
            .layout(
                LayoutStyle::flex(Axis::Horizontal)
                    .size(Size::new(Dimension::Fill, Dimension::Auto))
                    .max_size(Size::new(
                        Dimension::Length(Length::units(760)),
                        Dimension::Auto,
                    ))
                    .padding(Length::units(9))
                    .gap(Length::units(4))
                    .align_self(Align::Center)
                    .shrink(0),
            )
            .style(
                Style::new()
                    .background(PANEL)
                    .rounded(Length::units(28))
                    .border(faceta::style::Border::all(Length::units(1), LINE))
                    .shadow(faceta::style::Shadow::soft(
                        Length::units(6),
                        Color::rgba(0, 0, 0, 40),
                    )),
            )
            .child(icon("attach", "Attach file", Message::Attach))
            .child(field)
            .child(icon("mic", "Voice input", Message::Mic))
            .child(send);
        let composer_row = Node::new(key("composer-row"))
            .kind(NodeKind::new("composer-row"))
            .layout(
                LayoutStyle::flex(Axis::Vertical)
                    .size(Size::new(Dimension::Fill, Dimension::Auto))
                    .padding_sides(faceta::style::Insets::new(
                        Length::ZERO,
                        Length::units(16),
                        Length::units(10),
                        Length::units(16),
                    )),
            )
            .style(Style::new().background(BG))
            .child(boxed)
            .child(
                Node::new(key("foot"))
                    .kind(NodeKind::new("foot"))
                    .layout(
                        LayoutStyle::flex(Axis::Horizontal)
                            .size(Size::new(
                                Dimension::Fill,
                                Dimension::Length(Length::units(36)),
                            ))
                            .padding(Length::units(8))
                            .align_self(Align::Center),
                    )
                    .style(Style::new().text(TextStyle::new().size(Length::units(12)).color(MUTE)))
                    .semantics(Semantics::new(
                        SemanticRole::new("chat", "foot"),
                        "This is a simulated chat. Replies are generated locally and may be wrong.",
                    )),
            );

        let mut main = Node::new(key("main"))
            .kind(NodeKind::new("main"))
            .layout(
                LayoutStyle::flex(Axis::Vertical).size(Size::new(Dimension::Fill, Dimension::Fill)),
            )
            .style(Style::new().background(BG))
            .child(header)
            .child(scroll);
        if state.welcome {
            main = main.child(welcome);
        }
        let mut main = main.child(composer_row);
        if let Some(notice) = state.notice {
            main = main.child(
                faceta::components::Toast::new(key("toast"), notice)
                    .dismiss(Message::Dismiss)
                    .view(&self.theme)
                    .layout(LayoutStyle::flex(Axis::Horizontal).absolute(
                        faceta::style::Insets::new(
                            None,
                            Some(Length::units(24)),
                            Some(Length::units(90)),
                            None,
                        ),
                    )),
            );
        }

        let app = Node::new(key("app"))
            .kind(NodeKind::new("app"))
            .layout(
                LayoutStyle::flex(Axis::Horizontal)
                    .size(Size::new(Dimension::Fill, Dimension::Fill)),
            )
            .style(Style::new().background(BG));
        if show_sidebar && narrow {
            // The overlay sidebar is painted last so it covers the thread.
            vec![app.child(main), sidebar(true)]
        } else if show_sidebar {
            vec![app.child(sidebar(false)).child(main)]
        } else {
            vec![app.child(main)]
        }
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
            Message::Paste(text) => {
                if !text.is_empty() {
                    let _ = state.composer.paste(&text);
                }
            }
            #[cfg(any(feature = "desktop", feature = "terminal"))]
            Message::Resized { width, .. } => state.viewport_width = width,
            Message::Send => {
                if state.current().is_none() {
                    state.new_chat();
                }
                if state.stream.is_some() {
                    state.stream = None;
                } else {
                    let prompt = state.composer.value().to_owned();
                    if !prompt.trim().is_empty() {
                        state.begin_reply(prompt, context);
                    }
                }
            }
            Message::Copy(text) => {
                let _ = context.plan(Pending::application(Effect::Copy(text)));
            }
            Message::Feedback(chat, reply, liked) => {
                if state.feedback.get(&(chat, reply)) == Some(&liked) {
                    state.feedback.remove(&(chat, reply));
                } else {
                    state.feedback.insert((chat, reply), liked);
                }
                state.notice("Thanks for the feedback", context);
            }
            Message::ClearNotice(id) => {
                if state.notice_id == id {
                    state.notice = None;
                }
            }
            Message::Stream(id) => state.stream_next(id, context),
            Message::Tick => {
                state.ticks = false;
                state.advance_motion(FRAME);
                state.tick(context);
            }
            Message::CloseMenus => {
                state.model_menu = false;
                state.theme_menu = false;
            }
            Message::Pick(index) => state.open(index),
            Message::Dismiss => state.notice = None,
            Message::ToggleSidebar => state.sidebar = !state.sidebar,
            Message::NewChat => {
                if state
                    .current()
                    .is_none_or(|current| !current.messages.is_empty())
                {
                    state.stream = None;
                    state.new_chat();
                }
            }
            Message::Chip(index) => {
                if let Some((title, hint)) = PROMPTS.get(index)
                    && state.stream.is_none()
                {
                    state.begin_reply(format!("{title}: {hint}"), context);
                }
            }
            Message::Attach | Message::Mic => {}
        }
        if !state.motion.is_empty() {
            state.tick(context);
        }
    }

    fn effect_completed(
        &self,
        state: &mut State,
        _operation: OperationId,
        completion: Completion<Effect>,
        context: &mut Update<'_, Message, Effect>,
    ) {
        state.notice(
            if matches!(completion, Completion::Finished(_)) {
                "Copied to clipboard"
            } else {
                "Clipboard unavailable"
            },
            context,
        );
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let mode = std::env::args().nth(1).unwrap_or_default();
    match mode.as_str() {
        #[cfg(feature = "desktop")]
        "native" => native(),
        #[cfg(not(feature = "desktop"))]
        "native" => Err("enable the desktop feature to use native mode".into()),
        #[cfg(feature = "terminal")]
        "terminal" => terminal::run(),
        #[cfg(not(feature = "terminal"))]
        "terminal" => Err("enable the terminal feature to use terminal mode".into()),
        // `bounds [width] [height]`: prints the solved boxes for comparison
        // with the browser's geometry.
        #[cfg(feature = "desktop")]
        "bounds" => {
            let width: f32 = std::env::args()
                .nth(2)
                .and_then(|value| value.parse().ok())
                .unwrap_or(1195.0);
            let height: f32 = std::env::args()
                .nth(3)
                .and_then(|value| value.parse().ok())
                .unwrap_or(976.0);
            bounds(width, height)
        }
        _ => headless(),
    }
}

/// Prints each node's solved box at a viewport, like `getBoundingClientRect`.
#[cfg(feature = "desktop")]
fn bounds(width: f32, height: f32) -> Result<(), Box<dyn Error>> {
    let state = State {
        viewport_width: width,
        ..State::default()
    };
    let host = Headless::new(ReferenceApp::new(), state, Limits::default())?;
    let snapshot = host.runtime().snapshot();
    let viewport = Size::new(
        Length::new(width).unwrap_or(Length::ZERO),
        Length::new(height).unwrap_or(Length::ZERO),
    );
    let solved = faceta_desktop::layout(&snapshot, viewport)?;
    for node in snapshot.nodes() {
        let Some(boxes) = solved.bounds(node.id()) else {
            continue;
        };
        println!(
            "{:<44} {:>8.2} {:>8.2} {:>8.2} {:>8.2}",
            node.path().as_str(),
            boxes.x,
            boxes.y,
            boxes.size.width.get(),
            boxes.size.height.get()
        );
    }
    Ok(())
}

fn headless() -> Result<(), Box<dyn Error>> {
    let mut host = Headless::new(ReferenceApp::new(), State::default(), Limits::default())?;
    let snapshot = host.runtime().snapshot();
    println!("{}", summary(&snapshot));
    println!("{}", tree(&snapshot, Options::default()));

    for ch in "gf".chars() {
        host.submit(Command::Message(Message::Edit(Edit::Insert(ch))))?;
    }
    host.submit(Command::Message(Message::Send))?;
    while host.step()?.is_some() {}

    println!("after the script: {}", summary(&host.runtime().snapshot()));
    println!("conformance: ok");
    Ok(())
}

/// Runs the same app in a native window, presenting through Vello and wgpu.
#[cfg(feature = "desktop")]
fn native() -> Result<(), Box<dyn Error>> {
    use faceta::core::identity::NodeId;
    use faceta::desktop::faceta_render;
    use faceta::desktop::winit;
    use faceta_desktop::{DesktopConfig, DesktopHandler, InputEvent, run};
    use winit::window::Window;

    struct Presenter {
        host: Headless<ReferenceApp>,
        renderer: Option<faceta_render::GpuRenderer>,
        size: (u32, u32),
        // Shaped runs, cached across frames by the framework helper.
        text: faceta_desktop::TextRuns,
        // Wall-clock time since the last frame, fed to the runtime clock so
        // scheduled work (like the streamed reply) can fire.
        clock: faceta_desktop::Clock,
        clipboard: Option<arboard::Clipboard>,
        // Icons parsed once from their SVG source.
        icons: icons::Set,
        // Pointer and interaction state, routed against the solved boxes.
        router: faceta_desktop::Router,
        // The last solved layout, shared by routing and painting.
        frame: faceta_desktop::FrameCache,
    }

    impl Presenter {
        fn advance_clock(&mut self) {
            let delta = self.clock.split();
            let _ = self.host.advance_by(delta);
        }

        fn drain(&mut self) {
            // Turns run against effects; the host stops at the first gap.
            loop {
                let turns = self.host.run_ready(64).unwrap_or_default();
                for effect in self.host.outstanding() {
                    let Effect::Copy(text) = &effect.request;
                    if self.clipboard.is_none() {
                        self.clipboard = arboard::Clipboard::new().ok();
                    }
                    let outcome = if self
                        .clipboard
                        .as_mut()
                        .is_some_and(|clipboard| clipboard.set_text(text.clone()).is_ok())
                    {
                        Completion::Finished(effect.request)
                    } else {
                        Completion::Failed("clipboard unavailable".to_owned())
                    };
                    let _ = self.host.runtime_mut().complete(effect.operation, outcome);
                }
                if turns < 64 {
                    break;
                }
            }
        }

        /// Draws each icon inside the box of the button that owns it.
        ///
        /// Icons are decorative outlines, so they are placed from the resolved
        /// bounds of their node instead of a hard-coded column.
        fn icon_shapes(
            &self,
            snapshot: &faceta::core::runtime::Snapshot,
            solved: &faceta::layout::LayoutResult<NodeId>,
        ) -> Vec<faceta_render::Shape> {
            let mut shapes = Vec::new();
            for node in snapshot.nodes() {
                let Some(bounds) = solved.bounds(node.id()).copied() else {
                    continue;
                };
                let Some(semantics) = node.semantics() else {
                    continue;
                };
                let role = semantics.role().name();
                let name = if matches!(role, "icon-button" | "menu-button") {
                    node.path().as_str().rsplit('/').next().unwrap_or_default()
                } else {
                    role
                };
                let mut bounds = bounds;
                // A code-header copy button draws its icon before its label.
                if name == "copy" && semantics.role().namespace() == "reference" {
                    bounds.x += 8.0;
                }
                let (icon, size, color) = match name {
                    "collapse" | "open" => ("sidebar", 18.0, MUTE),
                    "theme" => ("sun", 18.0, MUTE),
                    "compose" | "attach" | "mic" => (name, 18.0, MUTE),
                    "send" => ("send", 18.0, BG),
                    "assistant" => ("spark", 18.0, ACC),
                    "new-chat" => {
                        bounds.x += 12.0;
                        bounds.size.width = Length::units(18);
                        ("plus", 18.0, TEXT)
                    }
                    "model" => {
                        // The chevron follows the label inside the trigger's
                        // trailing padding, like the gap in `#model`.
                        let text = node.text();
                        let style = node
                            .style()
                            .text
                            .unwrap_or_else(|| TextStyle::new().size(Length::units(17)));
                        let width = faceta::desktop::shape(
                            text,
                            &style,
                            Length::new(bounds.size.width.get()).unwrap_or(Length::ZERO),
                        )
                        .map(|shaped| shaped.size().0)
                        .unwrap_or(bounds.size.width.get() - 43.0);
                        bounds.x += 7.0 + width + 6.0;
                        bounds.size.width = Length::units(18);
                        ("chevron", 18.0, TEXT)
                    }
                    "copy"
                        if node
                            .semantics()
                            .is_some_and(|s| s.role().namespace() == "reference") =>
                    {
                        // `.ph svg`: a 14-unit icon leading the label, inside
                        // the button's 8-unit padding.
                        bounds.x += 8.0;
                        bounds.size.width = Length::units(14);
                        ("copy", 14.0, Color::rgb(180, 184, 194))
                    }
                    "copy" | "up" | "down" | "re" => (name, 16.0, MUTE),
                    _ => continue,
                };
                shapes.extend(icons::draw(&self.icons, icon, bounds, size, color));
            }
            shapes
        }

        /// Collects text runs for every labelled node at its box origin.
        /// Collects text runs for the nodes that show text.
        ///
        /// Icon-only controls are painted as shapes, so they are filtered
        /// out here; everything else goes through the framework helper.
        fn text_runs(
            &mut self,
            snapshot: &faceta::core::runtime::Snapshot,
            solved: &faceta::layout::LayoutResult<NodeId>,
        ) -> Vec<faceta_render::TextRun> {
            self.text.collect(snapshot, solved, |node| {
                let role = node
                    .semantics()
                    .map(|semantics| semantics.role().name())
                    .unwrap_or_default();
                // A chat-scoped "copy" is an icon button, not the code header.
                let chat_copy = role == "copy"
                    && node
                        .semantics()
                        .is_some_and(|semantics| semantics.role().namespace() == "chat");
                !chat_copy
                    && !matches!(
                        role,
                        "open"
                            | "collapse"
                            | "compose"
                            | "theme"
                            | "attach"
                            | "mic"
                            | "send"
                            | "assistant"
                            | "progress"
                            | "option"
                            | "delete"
                            | "up"
                            | "down"
                            | "re"
                    )
            })
        }
    }

    impl DesktopHandler for Presenter {
        fn attached(&mut self, window: &std::sync::Arc<Window>) {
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
            self.advance_clock();
            if let InputEvent::Resized { width, height, .. } = event {
                self.size = (width.max(1.0) as u32, height.max(1.0) as u32);
                if let Some(renderer) = self.renderer.as_mut() {
                    renderer.resize(self.size.0, self.size.1);
                }
                let _ = self
                    .host
                    .submit(Command::Message(Message::Resized { width, height }));
            } else {
                let snapshot = self.host.runtime().snapshot();
                let viewport = Size::new(
                    Length::new(self.size.0 as f32).unwrap_or(Length::ZERO),
                    Length::new(self.size.1 as f32).unwrap_or(Length::ZERO),
                );
                if let Ok(frame) = self.frame.solve(&snapshot, viewport) {
                    for action in self.router.route_snapshot(&event, &snapshot, frame.areas()) {
                        let _ = self
                            .host
                            .submit(Command::Action(action.request(snapshot.revision())));
                    }
                }
            }
            self.drain();
        }

        fn next_redraw(&self) -> Option<std::time::Instant> {
            self.host
                .runtime()
                .next_deadline()
                .and_then(|when| self.clock.deadline(self.host.now(), when))
        }

        fn redraw(&mut self) {
            if self.renderer.is_none() {
                return;
            }
            // Advance the runtime clock by the elapsed real time, then run
            // whatever became due. Steps are bounded so a slow frame cannot
            // lock the loop.
            self.advance_clock();
            self.drain();
            let snapshot = self.host.runtime().snapshot();
            // Solve at the real window size so filled boxes match the surface.
            let viewport = Size::new(
                Length::new(self.size.0 as f32).unwrap_or(Length::ZERO),
                Length::new(self.size.1 as f32).unwrap_or(Length::ZERO),
            );
            // One solve per frame. The boxes are cloned because painting below
            // takes `&mut self` for the shape caches; the map holds one entry
            // per node, so this is far cheaper than solving again.
            let solved = self.frame.solve(&snapshot, viewport);
            let solved = match solved {
                Ok(frame) => frame.result().clone(),
                Err(_) => return,
            };
            let caret_shapes: Vec<_> = self
                .router
                .focused()
                .and_then(|node| faceta_desktop::paint_caret(&snapshot, &solved, node))
                .into_iter()
                .collect();
            let painted = faceta_render::paint_boxes(&snapshot, &solved);
            // One ring per progress node, drawn from its resolved box, plus
            // the SVG icons of the buttons.
            let mut shapes = Vec::new();
            for node in snapshot.nodes() {
                let kind = node
                    .semantics()
                    .map(|semantics| semantics.role().name())
                    .unwrap_or_default();
                if kind != "progress" {
                    continue;
                }
                let Some(bounds) = solved.bounds(node.id()).copied() else {
                    continue;
                };
                // The value lives in the accessible name ("Context 17%").
                let percent = node
                    .semantics()
                    .and_then(|semantics| {
                        semantics.name().split(' ').next_back()?.strip_suffix('%')
                    })
                    .and_then(|digits| digits.parse::<f32>().ok())
                    .unwrap_or(0.0)
                    .clamp(0.0, 100.0)
                    / 100.0;
                let stroke = 3.0;
                let center = (
                    bounds.x + bounds.size.width.get() / 2.0,
                    bounds.y + bounds.size.height.get() / 2.0,
                );
                let radius = (bounds.size.width.get() / 2.0 - stroke / 2.0).max(1.0);
                let start = -std::f32::consts::FRAC_PI_2;
                // The track shows the whole circle behind the value.
                let track =
                    faceta::icon::Path::arc(center, radius, start, start + std::f32::consts::TAU);
                shapes.push(faceta_render::Shape::from_path(
                    &track,
                    (0.0, 0.0),
                    LINE,
                    stroke,
                ));
                if percent > 0.0 {
                    let arc = faceta::icon::Path::arc(
                        center,
                        radius,
                        start,
                        start + std::f32::consts::TAU * percent,
                    );
                    shapes.push(faceta_render::Shape::from_path(
                        &arc,
                        (0.0, 0.0),
                        ACC,
                        stroke,
                    ));
                }
            }
            shapes.extend(self.icon_shapes(&snapshot, &solved));
            let runs = self.text_runs(&snapshot, &solved);
            if std::env::var_os("FACETA_DEBUG").is_some() {
                for node in snapshot.nodes() {
                    eprintln!(
                        "{:?} {:?} name={:?}",
                        node.path(),
                        solved.bounds(node.id()).map(|boxes| (
                            boxes.x,
                            boxes.y,
                            boxes.size.width.get(),
                            boxes.size.height.get()
                        )),
                        node.semantics().map(|semantics| semantics.name()),
                    );
                }
            }
            // Composition, clipping, and paint order belong to the renderer.
            let scene = faceta_render::compose_frame(&faceta_render::FrameScene {
                painted: &painted,
                text: &runs,
                shapes: &shapes,
                over: &caret_shapes,
            });
            if let Some(renderer) = self.renderer.as_mut() {
                let _ = renderer.present(&scene);
            }
        }
    }

    let app = ReferenceApp::new();
    let host = Headless::new(app, State::default(), Limits::default())?;
    let snapshot = host.runtime().snapshot();
    let mut router = faceta_desktop::Router::new();
    if let Some(field) = snapshot.nodes().iter().find(|node| {
        node.semantics()
            .is_some_and(|semantics| semantics.actions().contains(&Action::Submit))
    }) {
        router.set_initial_focus(field.id());
    }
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
            text: faceta_desktop::TextRuns::new().with_fade(TOKEN_FADE),
            clock: faceta_desktop::Clock::new(),
            clipboard: None,
            icons: icons::Set::new(),
            router,
            frame: faceta_desktop::FrameCache::new(),
        },
    )?;
    Ok(())
}
