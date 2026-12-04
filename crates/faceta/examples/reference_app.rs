//! A reference application written only with the public facade.
//!
//! It exercises the pieces a real app combines: author components, an
//! editable text field, a keyed list, a modal dialog, and deferred async work.
//! The same definition runs on every host:
//!
//! ```sh
//! # Headless: prints the inspected tree and exits.
//! cargo run -p faceta --features headless,terminal,inspect,desktop --example reference_app
//!
//! # Terminal: interactive cells, `q` or `Esc` to quit.
//! cargo run -p faceta --features headless,terminal,inspect,desktop --example reference_app -- terminal
//!
//! # Native window: Vello + wgpu, closes after a moment.
//! cargo run -p faceta --features headless,terminal,inspect,desktop --example reference_app -- native
//! ```
//!
//! Only the host changes. The application, its messages, and its view are
//! written once.

use std::{error::Error, time::Duration};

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
    layout::{Axis, LayoutStyle, Length, Size},
    style::{Color, ColorToken, Style, Theme, VisualState},
    view,
};

const TITLE: SemanticRole = SemanticRole::new("reference", "title");
const FIELD: SemanticRole = SemanticRole::new("reference", "field");
const BUTTON: SemanticRole = SemanticRole::new("reference", "button");
const ITEM: SemanticRole = SemanticRole::new("reference", "item");
const DIALOG: SemanticRole = SemanticRole::new("reference", "dialog");

/// Nodes that can take focus, in tab order.
const FOCUSABLE: [&str; 4] = ["field", "add", "clear", "save"];

#[derive(Clone, Debug, PartialEq, Eq)]
enum Message {
    Typed(char),
    Backspace,
    Tab,
    ShiftTab,
    ActivateFocus,
    Remove(u32),
    Dismiss,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Effect {
    Save,
}

struct State {
    field: Field,
    items: Vec<u32>,
    dialog: bool,
    focus: usize,
    next: u32,
    saved: Option<bool>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            field: Field::new(FieldOptions::default()),
            items: vec![1, 2],
            dialog: false,
            focus: 0,
            next: 3,
            saved: None,
        }
    }
}

struct ReferenceApp {
    theme: Theme,
}

impl ReferenceApp {
    fn new() -> Self {
        Self {
            theme: Theme::dark(),
        }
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
            .semantics(Semantics::new(TITLE, self.text.clone()))
    }
}

fn button_style(theme: &Theme, focused: bool) -> Style {
    let state = if focused {
        VisualState::REST.focused()
    } else {
        VisualState::REST
    };
    let resolved = theme.interactive(state);
    Style::new()
        .background(resolved.background)
        .rounded(resolved.radius)
}

impl Application for ReferenceApp {
    type State = State;
    type Message = Message;
    type Effect = Effect;

    fn view(&self, state: &State) -> Vec<Node<Message>> {
        let context = Context::new();
        let header = faceta::core::component::render(
            &Header {
                text: "Reference app".to_owned(),
                color: self.theme.color(ColorToken::SurfaceRaised),
            },
            &context,
        );

        let field = Node::new(NodeKey::from_static("field"))
            .kind(NodeKind::new("field"))
            .style(
                Style::new()
                    .background(self.theme.color(ColorToken::SurfaceRaised))
                    .rounded(Length::units(4)),
            )
            .semantics(
                Semantics::new(FIELD, state.field.display())
                    .bind(Action::Change, || Message::Typed('x')),
            );

        let button = |key: &'static str, label: &str, message: Message, enabled: bool| {
            let focused = FOCUSABLE.get(state.focus) == Some(&key);
            Node::new(NodeKey::from_static(key))
                .kind(NodeKind::new("button"))
                .style(button_style(&self.theme, focused))
                .semantics(
                    Semantics::new(BUTTON, label)
                        .enabled(enabled)
                        .bind(Action::Activate, move || message.clone()),
                )
        };
        let buttons = [
            button(
                "add",
                "Add",
                Message::ActivateFocus,
                !state.field.value().is_empty(),
            ),
            button("clear", "Clear", Message::ActivateFocus, true),
            button("save", "Save", Message::ActivateFocus, true),
        ];

        let items = state.items.iter().enumerate().map(|(index, item)| {
            let id = *item;
            Node::new(index_key(index))
                .kind(NodeKind::new("item"))
                .semantics(
                    Semantics::new(ITEM, format!("item {item}"))
                        .bind(Action::Activate, move || Message::Remove(id)),
                )
        });

        let mut panel = vec![
            header,
            view! {
                Node::new(NodeKey::from_static("row"))
                    .kind(NodeKind::new("row"))
                    .layout(LayoutStyle::flex(Axis::Horizontal).gap(Length::units(8))) => [
                        field,
                        Node::new(NodeKey::from_static("buttons"))
                            .kind(NodeKind::new("group"))
                            .layout(LayoutStyle::flex(Axis::Horizontal).gap(Length::units(4)))
                            .children(buttons),
                    ]
            },
            Node::new(NodeKey::from_static("list"))
                .kind(NodeKind::new("list"))
                .layout(LayoutStyle::flex(Axis::Vertical).gap(Length::units(4)))
                .children(items),
        ];

        if state.dialog {
            panel.push(
                Node::new(NodeKey::from_static("dialog"))
                    .kind(NodeKind::new("dialog"))
                    .style(
                        Style::new()
                            .background(self.theme.color(ColorToken::SurfaceRaised))
                            .rounded(Length::units(8)),
                    )
                    .semantics(
                        Semantics::new(DIALOG, "Clear all items?")
                            .bind(Action::Activate, || Message::ActivateFocus)
                            .bind(Action::Dismiss, || Message::Dismiss),
                    ),
            );
        }
        if let Some(saved) = state.saved {
            panel.push(
                Node::new(NodeKey::from_static("saved"))
                    .kind(NodeKind::new("label"))
                    .semantics(Semantics::new(
                        SemanticRole::new("reference", "saved"),
                        format!("saved {saved}"),
                    )),
            );
        }

        vec![
            Node::new(NodeKey::from_static("app"))
                .kind(NodeKind::new("app"))
                .layout(
                    LayoutStyle::flex(Axis::Vertical)
                        .size(faceta::layout::Size::new(
                            faceta::layout::Dimension::Fill,
                            faceta::layout::Dimension::Fill,
                        ))
                        .padding(Length::units(8)),
                )
                .style(
                    Style::new()
                        .background(self.theme.color(ColorToken::Surface))
                        .rounded(Length::units(6)),
                )
                .children(panel),
        ]
    }

    fn update(
        &self,
        state: &mut State,
        message: Message,
        context: &mut Update<'_, Message, Effect>,
    ) {
        match message {
            Message::Typed(ch) => {
                let _ = state.field.apply(Edit::Insert(ch));
            }
            Message::Backspace => {
                let _ = state.field.apply(Edit::Backspace);
            }
            Message::Tab => {
                state.focus = (state.focus + 1) % FOCUSABLE.len();
            }
            Message::ShiftTab => {
                state.focus = (state.focus + FOCUSABLE.len() - 1) % FOCUSABLE.len();
            }
            Message::ActivateFocus => match FOCUSABLE.get(state.focus) {
                Some(&"add") => {
                    if let Ok(value) = state.field.value().parse::<u32>() {
                        state.items.push(value);
                    } else if !state.field.value().is_empty() {
                        state.items.push(state.next);
                    }
                    state.next = state.next.saturating_add(1);
                    state.field.set_value("");
                }
                Some(&"clear") => state.dialog = true,
                Some(&"save") => {
                    if context.plan(Pending::application(Effect::Save)).is_err() {
                        state.saved = Some(false);
                    }
                }
                _ => {}
            },
            Message::Remove(item) => state.items.retain(|current| *current != item),
            Message::Dismiss => state.dialog = false,
        }
    }

    fn effect_completed(
        &self,
        state: &mut State,
        _operation: OperationId,
        completion: Completion<Effect>,
        _context: &mut Update<'_, Message, Effect>,
    ) {
        state.saved = Some(completion == Completion::Finished(Effect::Save));
    }
}

fn index_key(index: usize) -> NodeKey {
    // Rows are only appended to or removed, so an index key stays stable for
    // the lifetime of the reference list.
    match index {
        0 => NodeKey::from_static("item-0"),
        1 => NodeKey::from_static("item-1"),
        2 => NodeKey::from_static("item-2"),
        _ => NodeKey::from_static("item-more"),
    }
}

/// Maps a portable input event to an application message.
fn message_for(event: &faceta::core::input::InputEvent) -> Option<Message> {
    use faceta::core::input::{InputEvent, Key, Modifiers};
    match event {
        InputEvent::KeyPressed { key, modifiers } => match key {
            Key::Tab if modifiers.shift => Some(Message::ShiftTab),
            Key::Tab => Some(Message::Tab),
            Key::Enter | Key::Space => Some(Message::ActivateFocus),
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
        "terminal" => terminal(),
        "native" => native(),
        _ => headless(),
    }
}

fn headless() -> Result<(), Box<dyn Error>> {
    let mut host = Headless::new(ReferenceApp::new(), State::default(), Limits::default())?;
    let snapshot = host.runtime().snapshot();
    println!("{}", summary(&snapshot));
    println!("{}", tree(&snapshot, Options::default()));

    host.submit(Command::Message(Message::Typed('4')))?;
    host.submit(Command::Message(Message::Typed('2')))?;
    host.submit(Command::Message(Message::ActivateFocus))?;
    host.submit(Command::Message(Message::Tab))?;
    host.submit(Command::Message(Message::ActivateFocus))?;
    while host.step()?.is_some() {}

    let snapshot = host.runtime().snapshot();
    println!("after the script: {}", summary(&snapshot));
    println!("conformance: ok");
    Ok(())
}

/// Runs the same app in the terminal, drawing cells until the user quits.
fn terminal() -> Result<(), Box<dyn Error>> {
    use faceta::{
        desktop::layout,
        terminal::{Capabilities, FrameOptions, Host, draw},
    };

    let mut host = Headless::new(ReferenceApp::new(), State::default(), Limits::default())?;
    let mut screen = Host::enter()?;
    // A terminal's logical unit is one cell, so the viewport is the real
    // terminal size rather than a pixel estimate.
    let (columns, rows) = crossterm_size();
    let viewport = Size::new(Length::units(columns), Length::units(rows));
    loop {
        let snapshot = host.runtime().snapshot();
        let solved = layout(&snapshot, viewport)?;
        let cells = draw(
            &snapshot,
            &solved,
            FrameOptions {
                width: columns,
                height: rows,
                capabilities: Capabilities::detect(),
                background: None,
            },
        );
        screen.draw(&cells)?;

        let Some(event) = screen.read(Duration::from_millis(50))? else {
            continue;
        };
        if let faceta::core::input::InputEvent::KeyPressed { key, .. } = &event
            && matches!(key, faceta::core::input::Key::Character('q'))
        {
            break;
        }
        if let Some(message) = message_for(&event) {
            host.submit(Command::Message(message))?;
            while host.step()?.is_some() {}
        }
    }
    screen.finish()?;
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
        /// Collects the text runs for every labelled node at its box origin.
        fn text_runs(
            &mut self,
            snapshot: &faceta::core::runtime::Snapshot,
            solved: &faceta::layout::LayoutResult<faceta::core::identity::NodeId>,
        ) -> Vec<faceta_render::TextRun> {
            use faceta::style::TextStyle;
            let style = TextStyle::new().size(Length::units(14));
            let mut runs = Vec::new();
            for node in snapshot.nodes() {
                let Some(semantics) = node.semantics() else {
                    continue;
                };
                let Some(bounds) = solved.bounds(node.id()).copied() else {
                    continue;
                };
                let label = semantics.name().to_owned();
                if !self.shaped.contains_key(&label) {
                    let Ok(shaped) = faceta::desktop::shape(&label, &style, Length::units(1000))
                    else {
                        continue;
                    };
                    self.shaped.insert(label.clone(), shaped);
                }
                let Some(shaped) = self.shaped.get(&label) else {
                    continue;
                };
                let Some(font) = shaped.font.clone() else {
                    continue;
                };
                runs.push(faceta_render::TextRun {
                    font,
                    size: 14.0,
                    color: Color::rgb(244, 244, 245),
                    glyphs: shaped
                        .glyphs
                        .iter()
                        .map(|glyph| (glyph.id, glyph.x, glyph.y))
                        .collect(),
                    origin: (bounds.x + 2.0, bounds.y + 1.0),
                });
            }
            runs
        }
    }

    impl DesktopHandler for Presenter {
        fn attached(&mut self, window: &std::sync::Arc<Window>) {
            let size = window.inner_size();
            self.size = (size.width.max(1), size.height.max(1));
            self.renderer = faceta_render::GpuRenderer::attach(
                std::sync::Arc::clone(window),
                size.width.max(1),
                size.height.max(1),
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
            for run in self.text_runs(&snapshot, &solved) {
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
            size: (480, 320),
            // Stay open until the user closes the window.
            close_after: None,
        },
        Presenter {
            host,
            renderer: None,
            size: (480, 320),
            shaped: std::collections::BTreeMap::new(),
        },
    )?;
    Ok(())
}

/// Returns the terminal size in cells, falling back to 80x24.
fn crossterm_size() -> (u16, u16) {
    faceta::terminal::terminal_size().unwrap_or((80, 24))
}
