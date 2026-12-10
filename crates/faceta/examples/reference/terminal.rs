//! Terminal presentation of the reference application.
//!
//! This is the same `ReferenceApp`, `State`, `Message`, and markdown as the
//! desktop and headless modes. Only the host differs: the projection is solved
//! with terminal cell metrics, drawn into a cell grid, and driven by the
//! portable input vocabulary.
//!
//! The layout mirrors the native one in cells: a sidebar with the selected
//! session, a header with the model and theme, messages with an avatar and a
//! bordered code card, a composer with a rounded outline, and a footer. What a
//! terminal cannot express (shadows, rounded corners, images) degrades to the
//! nearest flat form instead of disappearing.
//!
//! Keys:
//!
//! - `Ctrl+C` quits.
//! - `Ctrl+B` toggles the sidebar.
//! - `Ctrl+Enter` sends the composer.
//! - `Tab` and `Shift+Tab` move focus, `Esc` dismisses a menu.
//!
//! Mouse input is routed through the same semantic hit areas as the desktop
//! host, so clicking a control dispatches the action it bound.

use std::{
    error::Error,
    time::{Duration, Instant},
};

use faceta::{
    core::{
        identity::{NodeId, NodeKey},
        input::{InputEvent, Key, Router, hit_areas},
        runtime::{Application, Command, Completion, Limits, Payload, Snapshot, Update},
        view::{Action, LayoutResult, Node, NodeKind, SemanticRole, Semantics},
    },
    headless::Headless,
    layout::{Axis, Dimension, LayoutStyle, Length, Size},
    style::{Border, Color, Style, TextStyle, Theme, Weight},
    terminal::{Capabilities, Cell, Cells, FrameOptions, Host, draw, layout, terminal_size},
};

use crate::{
    Effect, Message, ReferenceApp, State, markdown,
    palette::{ACC, BG, HOVER, LINE, MUTE, PANEL, SIDE, TEXT, USER},
};

/// How long the loop waits for input when nothing is scheduled.
const IDLE: Duration = Duration::from_millis(200);

/// The sidebar width in cells, close to the native 268-unit column.
const SIDEBAR: u16 = 26;

/// The glyph a terminal icon uses, chosen by role.
///
/// A terminal cannot draw the SVG set, so each icon becomes a symbol with an
/// ASCII fallback, in the spirit of the native outlines.
fn icon(role: &str) -> &'static str {
    match role {
        "collapse" | "open" => "▤",
        "compose" | "new-chat" => "✎",
        "theme" => "☀",
        "attach" => "⊕",
        "mic" => "◉",
        "send" => "↑",
        "stop" => "■",
        "assistant" => "✦",
        "copy" => "⧉",
        "up" => "↑",
        "down" => "↓",
        "re" => "↻",
        _ => "•",
    }
}

/// Runs the reference application in the terminal until the user quits.
///
/// # Errors
///
/// Returns an error when the terminal cannot be entered, configured, or
/// restored, or when the runtime cannot be started.
pub(super) fn run() -> Result<(), Box<dyn Error>> {
    let mut terminal = Host::enter()?;
    let capabilities = terminal.capabilities();
    let (mut columns, mut rows) = terminal_size()?;

    // The sidebar starts visible when the terminal is wide enough for both.
    let state = State {
        sidebar: columns >= 80,
        viewport_width: f32::from(columns),
        ..State::default()
    };

    let app = TerminalApp(ReferenceApp::new());
    let mut host = Headless::new(app, state, Limits::default())?;
    let mut router = Router::new();
    let mut clipboard: Option<arboard::Clipboard> = None;
    let mut clock = Instant::now();

    focus_composer(&mut router, &host.runtime().snapshot());

    loop {
        advance(&mut host, &mut clock);
        drain(&mut host, &mut clipboard);
        let snapshot = host.runtime().snapshot();
        let viewport = Size::new(Length::units(columns), Length::units(rows));
        let (cells, areas) = match layout(&snapshot, viewport) {
            Ok(solved) => {
                let areas = hit_areas(&snapshot, &solved);
                let mut cells = render(&snapshot, &solved, columns, rows, capabilities);
                if let Some(field) = composer(&snapshot).filter(|id| router.focused() == Some(*id))
                    && let Some(caret) = caret(&snapshot, field)
                {
                    paint_caret(&mut cells, &solved, field, caret);
                }
                (cells, areas)
            }
            Err(_) => {
                let mut cells = Cells::new(columns, rows);
                cells.write(0, 0, "terminal too small");
                (cells, Vec::new())
            }
        };
        terminal.draw(&cells)?;

        let timeout = next_timeout(&host);
        let Some(event) = terminal.read(timeout)? else {
            continue;
        };
        if quit(&event) {
            break;
        }
        match &event {
            InputEvent::Resized { width, height, .. } => {
                columns = width.max(1.0) as u16;
                rows = height.max(1.0) as u16;
                let _ = host.submit(Command::Message(Message::Resized {
                    width: *width,
                    height: *height,
                }));
            }
            _ => {
                if let Some(message) = shortcut(&event) {
                    let _ = host.submit(Command::Message(message));
                } else {
                    for emitted in router.route_snapshot(&event, &snapshot, &areas) {
                        let request = emitted.request(snapshot.revision());
                        let _ = host.submit(Command::Action(request));
                    }
                }
                // A pointer press moves focus, so a later edit reaches what was
                // clicked; without a focused control, typing returns to the
                // composer rather than being lost.
                if matches!(&event, InputEvent::PointerPressed(_)) && router.focused().is_none() {
                    focus_composer(&mut router, &host.runtime().snapshot());
                }
            }
        }
    }

    terminal.finish()?;
    Ok(())
}

/// The reference app with a compact, cell-sized projection.
///
/// Behavior stays in [`ReferenceApp`]: this wrapper only replaces the view, so
/// every message means the same thing in every host.
struct TerminalApp(ReferenceApp);

impl Application for TerminalApp {
    type State = State;
    type Message = Message;
    type Effect = Effect;

    fn view(&self, state: &State) -> Vec<Node<Message>> {
        view(state)
    }

    fn update(
        &self,
        state: &mut State,
        message: Message,
        context: &mut Update<'_, Message, Effect>,
    ) {
        self.0.update(state, message, context);
    }

    fn effect_completed(
        &self,
        state: &mut State,
        operation: faceta::core::runtime::OperationId,
        completion: Completion<Effect>,
        context: &mut Update<'_, Message, Effect>,
    ) {
        self.0
            .effect_completed(state, operation, completion, context);
    }
}

/// A static node key.
fn key(segment: &'static str) -> NodeKey {
    NodeKey::from_static(segment)
}

/// A stable key for a repeated row.
fn indexed(prefix: &str, index: usize) -> NodeKey {
    format!("{prefix}{index}")
        .parse()
        .unwrap_or_else(|_| key("row"))
}

/// A one-row text line.
fn line(node_key: NodeKey, text: impl Into<String>) -> Node<Message> {
    styled(node_key, text, TextStyle::new().color(TEXT))
}

/// A one-row line with an explicit text style.
fn styled(node_key: NodeKey, text: impl Into<String>, style: TextStyle) -> Node<Message> {
    Node::new(node_key)
        .kind(NodeKind::new("line"))
        .layout(LayoutStyle::flex(Axis::Horizontal).size(Size::new(
            Dimension::Fill,
            Dimension::Length(Length::units(1)),
        )))
        .style(Style::new().text(style))
        .semantics(Semantics::new(
            SemanticRole::new("reference", "line"),
            text.into(),
        ))
}

/// A one-row action with a bound activation.
fn button(
    node_key: NodeKey,
    label: impl Into<String>,
    message: Message,
    role: &'static str,
) -> Node<Message> {
    styled_button(node_key, label, message, role, TextStyle::new().color(ACC))
}

/// A one-row action with a bound activation and an explicit label style.
fn styled_button(
    node_key: NodeKey,
    label: impl Into<String>,
    message: Message,
    role: &'static str,
    style: TextStyle,
) -> Node<Message> {
    Node::new(node_key)
        .kind(NodeKind::new("button"))
        .layout(LayoutStyle::flex(Axis::Horizontal).size(Size::new(
            Dimension::Auto,
            Dimension::Length(Length::units(1)),
        )))
        .style(Style::new().text(style))
        .semantics(
            Semantics::new(SemanticRole::new("terminal", role), label.into())
                .bind(Action::Activate, move || message.clone()),
        )
}

/// Splits text into lines no wider than `width` cells, breaking at spaces.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut lines = Vec::new();
    for source in text.lines() {
        if source.is_empty() {
            lines.push(String::new());
            continue;
        }
        let mut current = String::new();
        for word in source.split_whitespace() {
            let mut word = word;
            while !word.is_empty() {
                let room = width.saturating_sub(current.chars().count() + 1);
                if current.is_empty() && word.chars().count() <= width {
                    current.push_str(word);
                    break;
                }
                if !current.is_empty() && word.chars().count() <= room {
                    current.push(' ');
                    current.push_str(word);
                    break;
                }
                if !current.is_empty() {
                    lines.push(std::mem::take(&mut current));
                    continue;
                }
                // A single word wider than the line is cut at the edge.
                let cut: String = word.chars().take(width).collect();
                word = &word[cut.len()..];
                lines.push(cut);
            }
        }
        lines.push(current);
    }
    lines
}

/// Wrapped text as one node per row.
fn paragraph(prefix: &str, text: &str, width: usize) -> Vec<Node<Message>> {
    let mut row = 0;
    paragraph_rows(prefix, text, width, &mut row)
}

/// Wrapped text as one node per row, sharing a row counter across blocks.
fn paragraph_rows(prefix: &str, text: &str, width: usize, row: &mut usize) -> Vec<Node<Message>> {
    wrap(text, width)
        .into_iter()
        .map(|text| {
            let node = line(indexed(&format!("{prefix}-{row}"), 0), text);
            *row += 1;
            node
        })
        .collect()
}

/// One row of rich text, keeping each span's style for the presenter.
fn rich(node_key: NodeKey, spans: &[markdown::Inline], _width: usize) -> Node<Message> {
    Node::new(node_key)
        .kind(NodeKind::new("line"))
        .layout(LayoutStyle::flex(Axis::Horizontal).size(Size::new(
            Dimension::Fill,
            Dimension::Length(Length::units(1)),
        )))
        .style(Style::new().text(TextStyle::new().color(TEXT)))
        .text(markdown::rich(spans))
        .semantics(Semantics::new(
            SemanticRole::new("reference", "line"),
            " ".to_owned(),
        ))
}

/// Markdown blocks as terminal rows.
fn markdown_lines(prefix: &str, text: &str, width: usize) -> Vec<Node<Message>> {
    let mut rows = Vec::new();
    // Every wrapped row needs its own key, so each block gets a unique prefix.
    let mut row = 0;
    for parsed in markdown::parse(text) {
        match parsed {
            markdown::Block::Heading(heading) => {
                rows.push(styled(
                    indexed(&format!("{prefix}-h{row}"), 0),
                    heading,
                    TextStyle::new()
                        .color(TEXT)
                        .weight(Weight::Bold)
                        .size(Length::units(2)),
                ));
                row += 1;
            }
            markdown::Block::Paragraph(spans) => {
                rows.push(rich(indexed(&format!("{prefix}-p{row}"), 0), &spans, width));
                row += 1;
            }
            markdown::Block::Item { marker, content } => {
                // `li`: the marker, then the item text.
                rows.push(styled(
                    indexed(&format!("{prefix}-m{row}"), 0),
                    format!(" {marker}"),
                    TextStyle::new().color(MUTE),
                ));
                rows.push(rich(
                    indexed(&format!("{prefix}-i{row}"), 0),
                    &content,
                    width.saturating_sub(2),
                ));
                row += 1;
            }
            markdown::Block::Code { language, lines } => {
                // `pre`: one bordered card, a muted header naming the
                // language, and the highlighted lines inside.
                let mut card = Node::new(indexed(&format!("{prefix}-code{row}"), 0))
                    .kind(NodeKind::new("code"))
                    .layout(
                        LayoutStyle::flex(Axis::Vertical)
                            .size(Size::new(Dimension::Fill, Dimension::Auto))
                            // Room for the one-cell outline, so no line
                            // collides with the border rows.
                            .padding_sides(faceta::style::Insets::new(
                                Length::units(1),
                                Length::units(1),
                                Length::units(1),
                                Length::units(1),
                            )),
                    )
                    .style(
                        Style::new()
                            .background(USER)
                            .border(Border::all(Length::units(1), LINE)),
                    );
                card = card.child(styled(
                    indexed(&format!("{prefix}-lang{row}"), 0),
                    format!(" {language}"),
                    TextStyle::new().color(MUTE),
                ));
                row += 1;
                for code in lines {
                    card = card.child(styled(
                        indexed(&format!("{prefix}-c{row}"), 0),
                        format!(" {code}"),
                        TextStyle::new().color(Color::rgb(198, 208, 220)),
                    ));
                    row += 1;
                }
                rows.push(card);
                row += 1;
            }
        }
    }
    rows
}

/// The frames of the streaming indicator.
const SPINNER: [&str; 4] = ["◐", "◓", "◑", "◒"];

/// Clock-driven presentation state the terminal adds to the shared app state.
trait Spinner {
    /// Returns the current spinner frame.
    fn spinner(&self) -> &'static str;
}

impl Spinner for State {
    fn spinner(&self) -> &'static str {
        // The runtime clock is virtual, so the frame comes from the stream's
        // own progress rather than wall time: it advances as tokens arrive.
        let offset = self.stream.as_ref().map_or(0, |stream| stream.offset);
        SPINNER
            .get((offset / 5) % SPINNER.len())
            .copied()
            .unwrap_or("◐")
    }
}

/// The whole compact projection.
fn view(state: &State) -> Vec<Node<Message>> {
    let columns = state.viewport_width.max(20.0) as usize;
    let main_width = if state.sidebar {
        columns.saturating_sub(usize::from(SIDEBAR))
    } else {
        columns
    };
    let mut app = Node::new(key("app"))
        .kind(NodeKind::new("app"))
        .layout(
            LayoutStyle::flex(Axis::Horizontal).size(Size::new(Dimension::Fill, Dimension::Fill)),
        )
        .style(Style::new().background(BG));
    if state.sidebar {
        app = app.child(sidebar_panel(state));
    }
    vec![app.child(main_panel(state, main_width))]
}

/// The session sidebar as a narrow column.
fn sidebar_panel(state: &State) -> Node<Message> {
    let mut side = Node::new(key("sidebar"))
        .kind(NodeKind::new("sidebar"))
        .layout(
            LayoutStyle::flex(Axis::Vertical)
                .size(Size::new(
                    Dimension::Length(Length::units(SIDEBAR)),
                    Dimension::Fill,
                ))
                .padding(Length::units(1))
                .gap(Length::units(0))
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
                ))
                .text(TextStyle::new().color(TEXT)),
        );
    side = side.child(
        Node::new(key("side-top"))
            .kind(NodeKind::new("row"))
            .layout(LayoutStyle::flex(Axis::Horizontal).size(Size::new(
                Dimension::Fill,
                Dimension::Length(Length::units(1)),
            )))
            .child(button(
                key("collapse"),
                "▤ ",
                Message::ToggleSidebar,
                "collapse",
            ))
            .child(button(key("compose"), " ✎", Message::NewChat, "compose")),
    );
    for (index, conversation) in state.conversations.iter().enumerate() {
        if conversation.messages.is_empty() {
            continue;
        }
        let selected = index == state.selected;
        side = side.child(
            Node::new(indexed("s", index))
                .kind(NodeKind::new("session"))
                .layout(
                    LayoutStyle::flex(Axis::Horizontal)
                        .size(Size::new(
                            Dimension::Fill,
                            Dimension::Length(Length::units(1)),
                        ))
                        .padding_sides(faceta::style::Insets::new(
                            Length::ZERO,
                            Length::units(1),
                            Length::ZERO,
                            Length::units(1),
                        )),
                )
                .style(
                    Style::new()
                        .background(if selected { HOVER } else { SIDE })
                        .text(
                            TextStyle::new()
                                .color(if selected { TEXT } else { MUTE })
                                .weight(if selected {
                                    Weight::Bold
                                } else {
                                    Weight::Regular
                                }),
                        ),
                )
                .semantics(
                    Semantics::new(
                        SemanticRole::new("chat", "session"),
                        conversation.title.clone(),
                    )
                    .bind(Action::Activate, move || Message::Pick(index)),
                ),
        );
    }
    side.child(styled(
        key("me"),
        "● You",
        TextStyle::new().color(TEXT).weight(Weight::Bold),
    ))
}

/// The header, thread, welcome, composer, and footer.
fn main_panel(state: &State, width: usize) -> Node<Message> {
    let text_width = width.saturating_sub(3);
    let mut main = Node::new(key("main"))
        .kind(NodeKind::new("main"))
        .layout(LayoutStyle::flex(Axis::Vertical).size(Size::new(Dimension::Fill, Dimension::Fill)))
        .style(Style::new().background(BG));

    // Menus float over the thread instead of pushing it down, like the
    // anchored panels of the native layout.
    let menu = if state.model_menu || state.theme_menu {
        let entries: Vec<Node<Message>> = if state.model_menu {
            crate::MODELS
                .iter()
                .enumerate()
                .map(|(index, model)| {
                    let marker = if *model == state.model { "(x)" } else { "( )" };
                    button(
                        indexed("m", index),
                        format!("{marker} {model}"),
                        Message::ChooseModel(model),
                        "option",
                    )
                })
                .collect()
        } else {
            crate::THEMES
                .iter()
                .enumerate()
                .map(|(index, theme)| {
                    let marker = if *theme == state.theme { "(x)" } else { "( )" };
                    button(
                        indexed("t", index),
                        format!("{marker} {theme}"),
                        Message::ChooseTheme(theme),
                        "option",
                    )
                })
                .collect()
        };
        // Wide enough for the longest entry, so nothing is clipped.
        let width = if state.model_menu {
            crate::MODELS
                .iter()
                .map(|model| model.chars().count() + 4)
                .max()
        } else {
            crate::THEMES
                .iter()
                .map(|theme| theme.chars().count() + 4)
                .max()
        }
        .unwrap_or(0);
        Some(
            Node::new(key("menu"))
                .kind(NodeKind::new("menu"))
                .layout(
                    LayoutStyle::flex(Axis::Vertical)
                        .size(Size::new(
                            Dimension::Length(Length::units(
                                u16::try_from(width.saturating_add(2)).unwrap_or(u16::MAX),
                            )),
                            Dimension::Auto,
                        ))
                        .absolute(faceta::style::Insets::new(
                            Some(Length::units(1)),
                            None,
                            None,
                            Some(Length::units(2)),
                        )),
                )
                .style(
                    Style::new()
                        .background(PANEL)
                        .border(Border::all(Length::units(1), LINE)),
                )
                .semantics(
                    Semantics::new(SemanticRole::new("terminal", "menu"), "Menu")
                        .bind(Action::Dismiss, || Message::CloseMenus),
                )
                .children(entries),
        )
    } else {
        None
    };

    let header_row = Node::new(key("header"))
        .kind(NodeKind::new("header"))
        .layout(
            LayoutStyle::flex(Axis::Horizontal)
                .size(Size::new(
                    Dimension::Fill,
                    Dimension::Length(Length::units(1)),
                ))
                .padding_sides(faceta::style::Insets::new(
                    Length::ZERO,
                    Length::units(1),
                    Length::ZERO,
                    Length::units(1),
                )),
        )
        .style(
            Style::new()
                .background(BG)
                .border(faceta::style::Border::sides(
                    faceta::style::Insets::new(
                        Length::ZERO,
                        Length::ZERO,
                        Length::units(1),
                        Length::ZERO,
                    ),
                    LINE,
                )),
        )
        .child(if state.sidebar {
            button(key("collapse"), "▤ ", Message::ToggleSidebar, "collapse")
        } else {
            button(key("open"), "▤ ", Message::ToggleSidebar, "open")
        })
        .child(button(
            key("model"),
            format!("{} ⌄ ", state.model),
            Message::ToggleModel,
            "model",
        ))
        .child(button(key("theme"), " ☀ ", Message::ToggleTheme, "theme"));
    main = main.child(header_row);

    let mut thread = Node::new(key("thread"))
        .kind(NodeKind::new("thread"))
        .layout(
            LayoutStyle::flex(Axis::Vertical)
                .size(Size::new(Dimension::Fill, Dimension::Auto))
                .grow(1)
                .min_size(Size::new(Dimension::Auto, Dimension::Length(Length::ZERO)))
                .scrolling(Size::new(0.0, state.scroll)),
        )
        .style(Style::new().background(BG).overflow_hidden());
    if let Some(conversation) = state.current().filter(|_| !state.welcome) {
        for (index, (from_user, text)) in conversation.messages.iter().enumerate() {
            let streaming = state
                .stream
                .as_ref()
                .is_some_and(|s| s.conversation == state.selected && s.message == index);
            if *from_user {
                thread = thread.children(paragraph(&format!("u{index}"), text, text_width));
            } else {
                thread = thread.child(styled(
                    indexed("who", index),
                    "✦ Claude",
                    TextStyle::new().color(ACC).weight(Weight::Bold),
                ));
                if streaming && text.is_empty() {
                    // The native ring spins; a terminal shows the same phase
                    // with a rotating glyph, advanced by the runtime clock.
                    thread = thread.child(styled(
                        indexed("thinking", index),
                        format!("  {} thinking", state.spinner()),
                        TextStyle::new().color(MUTE),
                    ));
                } else {
                    thread =
                        thread.children(markdown_lines(&format!("b{index}"), text, text_width));
                }
                if !streaming {
                    let active = state.feedback.get(&(state.selected, index)).copied();
                    let actions = Node::new(indexed("acts", index))
                        .kind(NodeKind::new("actions"))
                        .layout(LayoutStyle::flex(Axis::Horizontal).size(Size::new(
                            Dimension::Fill,
                            Dimension::Length(Length::units(1)),
                        )))
                        .child(button(
                            indexed("copy", index),
                            "⧉",
                            Message::Copy(text.clone()),
                            "copy",
                        ))
                        // An active vote is tinted, as `.acts .on` does.
                        .child(styled_button(
                            indexed("up", index),
                            "↑ ",
                            Message::Feedback(state.selected, index, true),
                            "up",
                            TextStyle::new().color(if active == Some(true) { ACC } else { MUTE }),
                        ))
                        .child(styled_button(
                            indexed("down", index),
                            "↓ ",
                            Message::Feedback(state.selected, index, false),
                            "down",
                            TextStyle::new().color(if active == Some(false) { ACC } else { MUTE }),
                        ))
                        .child(button(indexed("re", index), "↻", Message::Dismiss, "re"));
                    thread = thread.child(actions);
                }
            }
        }
    }
    if state.welcome {
        thread = thread
            .child(line(key("welcome"), "What can I help with?"))
            .children(
                crate::PROMPTS
                    .iter()
                    .enumerate()
                    .map(|(index, (title, hint))| {
                        button(
                            indexed("chip", index),
                            format!(" {title}: {hint}"),
                            Message::Chip(index),
                            "chip",
                        )
                    }),
            );
    }
    main = main.child(thread);

    if let Some(notice) = state.notice {
        main = main.child(
            Node::new(key("toast"))
                .kind(NodeKind::new("toast"))
                .layout(LayoutStyle::flex(Axis::Horizontal).size(Size::new(
                    Dimension::Fill,
                    Dimension::Length(Length::units(1)),
                )))
                .style(
                    Style::new()
                        .background(PANEL)
                        .text(TextStyle::new().color(TEXT)),
                )
                .semantics(Semantics::new(
                    SemanticRole::new("chat", "toast"),
                    format!(" {notice}"),
                )),
        );
    }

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
        .view(&Theme::dark())
        .layout(
            LayoutStyle::flex(Axis::Horizontal)
                .size(Size::new(
                    Dimension::Fill,
                    Dimension::Length(Length::units(1)),
                ))
                .grow(1),
        );
    let send = Node::new(key("send"))
        .kind(NodeKind::new("button"))
        .layout(LayoutStyle::flex(Axis::Horizontal).size(Size::new(
            Dimension::Auto,
            Dimension::Length(Length::units(1)),
        )))
        .style(Style::new().text(TextStyle::new().color(ACC)))
        .semantics(
            Semantics::new(
                SemanticRole::new("chat", "send"),
                if state.stream.is_some() {
                    " ■ "
                } else {
                    " ↑ "
                },
            )
            .enabled(state.stream.is_some() || !state.composer.value().is_empty())
            .bind(Action::Activate, || Message::Send),
        );
    main = main
        .child(
            Node::new(key("composer-row"))
                .kind(NodeKind::new("composer-row"))
                .layout(
                    LayoutStyle::flex(Axis::Horizontal)
                        .size(Size::new(
                            Dimension::Fill,
                            Dimension::Length(Length::units(3)),
                        ))
                        .padding_sides(faceta::style::Insets::new(
                            Length::ZERO,
                            Length::units(2),
                            Length::ZERO,
                            Length::units(2),
                        )),
                )
                .style(Style::new().background(BG))
                .child(
                    Node::new(key("box"))
                        .kind(NodeKind::new("box"))
                        .layout(
                            LayoutStyle::flex(Axis::Horizontal)
                                .size(Size::new(
                                    Dimension::Fill,
                                    Dimension::Length(Length::units(3)),
                                ))
                                .padding_sides(faceta::style::Insets::new(
                                    Length::units(1),
                                    Length::units(1),
                                    Length::units(1),
                                    Length::units(1),
                                )),
                        )
                        .style(
                            Style::new()
                                .background(PANEL)
                                .border(Border::all(Length::units(1), LINE)),
                        )
                        .child(button(key("attach"), " ⊕ ", Message::Attach, "attach"))
                        .child(field)
                        .child(button(key("mic"), " ◉ ", Message::Mic, "mic"))
                        .child(send),
                ),
        )
        .child(
            Node::new(key("foot"))
                .kind(NodeKind::new("foot"))
                .layout(LayoutStyle::flex(Axis::Horizontal).size(Size::new(
                    Dimension::Fill,
                    Dimension::Length(Length::units(1)),
                )))
                .style(Style::new().text(TextStyle::new().color(MUTE)))
                .semantics(Semantics::new(
                    SemanticRole::new("chat", "foot"),
                    " simulated chat  ·  Ctrl+B sidebar  ·  Ctrl+C quit",
                )),
        );
    // Appended last so the floating menu paints over the thread.
    if let Some(menu) = menu {
        main = main.child(menu);
    }
    main
}

/// Moves the runtime clock by the time spent since the last frame.
fn advance(host: &mut Headless<TerminalApp>, clock: &mut Instant) {
    let delta = clock.elapsed();
    *clock = Instant::now();
    let _ = host.advance_by(delta);
}

/// Runs everything that is ready and completes planned effects.
fn drain(host: &mut Headless<TerminalApp>, clipboard: &mut Option<arboard::Clipboard>) {
    loop {
        // Turns run against effects; the host stops at the first gap.
        let turns = host.run_ready(64).unwrap_or_default();
        for effect in host.outstanding() {
            let operation = effect.operation;
            let Effect::Copy(text) = effect.request;
            if clipboard.is_none() {
                *clipboard = arboard::Clipboard::new().ok();
            }
            let copied = clipboard
                .as_mut()
                .is_some_and(|clipboard| clipboard.set_text(text.clone()).is_ok());
            let outcome = if copied {
                Completion::Finished(Effect::Copy(text))
            } else {
                Completion::Failed("clipboard unavailable".to_owned())
            };
            let _ = host.runtime_mut().complete(operation, outcome);
        }
        if turns < 64 {
            break;
        }
    }
}

/// How long to wait for input before the next scheduled turn.
fn next_timeout(host: &Headless<TerminalApp>) -> Duration {
    host.runtime().next_deadline().map_or(IDLE, |deadline| {
        deadline.saturating_sub(host.now()).min(IDLE)
    })
}

/// Draws the projection into a cell grid with the terminal's capabilities.
fn render(
    snapshot: &Snapshot,
    solved: &LayoutResult<NodeId>,
    width: u16,
    height: u16,
    capabilities: Capabilities,
) -> Cells {
    draw(
        snapshot,
        solved,
        FrameOptions {
            width,
            height,
            capabilities,
            background: Some(BG),
        },
    )
}

/// Marks the caret with a reversed cell.
///
/// The caret is a byte offset into the text the presenter shows, so it is
/// converted to a character column first. A long value clips at the box edge.
fn paint_caret(cells: &mut Cells, solved: &LayoutResult<NodeId>, field: NodeId, caret: usize) {
    let Some(bounds) = solved.bounds(field).copied() else {
        return;
    };
    let offset = u16::try_from(caret).unwrap_or(u16::MAX);
    let left = bounds.x.max(0.0).round() as u16;
    let right = (bounds.x + bounds.size.width.get()).max(1.0).round() as u16;
    let x = left
        .saturating_add(1)
        .saturating_add(offset)
        .min(right.saturating_sub(1));
    let y = bounds.y.max(0.0).round() as u16;
    let Some(cell) = cells.get(x, y).cloned() else {
        return;
    };
    if cell.continuation {
        return;
    }
    cells.set(
        x,
        y,
        Cell {
            foreground: Some(BG),
            background: Some(TEXT),
            ..cell
        },
    );
}

/// The caret column, in characters, of the focused composer.
fn caret(snapshot: &Snapshot, field: NodeId) -> Option<usize> {
    let node = snapshot.nodes().iter().find(|node| node.id() == field)?;
    let offset = node.text_caret()?;
    Some(node.text().get(..offset)?.chars().count())
}

/// Points logical focus at the composer.
fn focus_composer(router: &mut Router, snapshot: &Snapshot) {
    if let Some(field) = composer(snapshot) {
        router.set_initial_focus(field);
    }
}

/// The composer input, which is the node advertising `Submit`.
fn composer(snapshot: &Snapshot) -> Option<NodeId> {
    snapshot
        .nodes()
        .iter()
        .find(|node| {
            node.semantics()
                .is_some_and(|semantics| semantics.actions().contains(&Action::Submit))
        })
        .map(|node| node.id())
}

/// Terminal-level shortcuts that are not semantic actions.
fn shortcut(event: &InputEvent) -> Option<Message> {
    let InputEvent::KeyPressed { key, modifiers } = event else {
        return None;
    };
    if modifiers.control {
        return match key {
            Key::Character('b') => Some(Message::ToggleSidebar),
            Key::Enter => Some(Message::Send),
            _ => None,
        };
    }
    None
}

/// Whether the event asks the host to stop.
fn quit(event: &InputEvent) -> bool {
    matches!(
        event,
        InputEvent::KeyPressed {
            key: Key::Character('c'),
            modifiers
        } if modifiers.control
    )
}

/// Keeps the unused icon table honest: every role a button may use resolves.
#[allow(dead_code)]
fn icon_for(role: &str) -> &'static str {
    icon(role)
}
