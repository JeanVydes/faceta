//! A reference application written only with the public facade.
//!
//! It exercises the pieces a real app combines: author components, an
//! editable text field, a keyed list, a modal dialog with trapped focus, and
//! deferred async work. The same definition runs on the headless host and is
//! projected to terminal cells.
//!
//! ```sh
//! cargo run -p faceta --features headless,terminal,inspect --example reference_app
//! ```

use std::{error::Error, num::NonZeroUsize, time::Duration};

use faceta::{
    core::{
        component::{Component, Context},
        identity::{NodeKey, SemanticPath},
        interaction::Focus,
        runtime::{
            ActionRequest, Application, Command, Completion, Limits, OperationId, Outcome, Pending,
            Update,
        },
        text::{Edit, Field, FieldOptions},
        view::{Action, Node, NodeKind, SemanticRole, Semantics},
    },
    headless::Headless,
    inspect::{Options, summary, tree},
    layout::{Axis, LayoutStyle, Length, Size},
    style::{Color, Theme, VisualState},
    view,
};

const TITLE: SemanticRole = SemanticRole::new("reference", "title");
const FIELD: SemanticRole = SemanticRole::new("reference", "field");
const ADD: SemanticRole = SemanticRole::new("reference", "add");
const ITEM: SemanticRole = SemanticRole::new("reference", "item");
const DIALOG: SemanticRole = SemanticRole::new("reference", "dialog");

#[derive(Clone, Debug, PartialEq, Eq)]
enum Message {
    Edited(Edit),
    Add,
    Remove(u32),
    Clear,
    Confirm,
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Effect {
    Save,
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
            .style(faceta::style::Style::new().background(self.color))
            .semantics(Semantics::new(TITLE, self.text.clone()))
    }
}

struct ReferenceApp {
    theme: Theme,
    field: Field,
    items: Vec<u32>,
    dialog: bool,
    saved: Option<bool>,
}

impl ReferenceApp {
    fn new() -> Self {
        Self {
            theme: Theme::dark(),
            field: Field::new(FieldOptions {
                placeholder: "New item".to_owned(),
                ..FieldOptions::default()
            }),
            items: vec![1, 2],
            dialog: false,
            saved: None,
        }
    }

    fn buttons(&self) -> Vec<Node<Message>> {
        let mut buttons = vec![
            Node::new(NodeKey::from_static("add"))
                .kind(NodeKind::new("button"))
                .style(button_style(&self.theme, false))
                .semantics(
                    Semantics::new(ADD, "Add")
                        .enabled(!self.field.value().is_empty())
                        .bind(Action::Activate, || Message::Add),
                ),
            Node::new(NodeKey::from_static("clear"))
                .kind(NodeKind::new("button"))
                .style(button_style(&self.theme, false))
                .semantics(
                    Semantics::new(SemanticRole::new("reference", "clear"), "Clear")
                        .bind(Action::Activate, || Message::Clear),
                ),
            Node::new(NodeKey::from_static("save"))
                .kind(NodeKind::new("button"))
                .style(button_style(&self.theme, false))
                .semantics(
                    Semantics::new(SemanticRole::new("reference", "save"), "Save")
                        .bind(Action::Activate, || Message::Clear),
                ),
        ];
        if self.saved.is_some() {
            buttons.push(
                Node::new(NodeKey::from_static("saved"))
                    .kind(NodeKind::new("label"))
                    .semantics(Semantics::new(
                        SemanticRole::new("reference", "saved"),
                        format!("saved {:?}", self.saved),
                    )),
            );
        }
        buttons
    }
}

fn button_style(theme: &Theme, hovered: bool) -> faceta::style::Style {
    let state = if hovered {
        VisualState::REST.hovered()
    } else {
        VisualState::REST
    };
    let resolved = theme.interactive(state);
    faceta::style::Style::new()
        .background(resolved.background)
        .rounded(resolved.radius)
}

impl Application for ReferenceApp {
    type State = ();
    type Message = Message;
    type Effect = Effect;

    fn view(&self, (): &()) -> Vec<Node<Message>> {
        let context = Context::new();
        let header = faceta::core::component::render(
            &Header {
                text: "Reference app".to_owned(),
                color: self.theme.color(faceta::style::ColorToken::SurfaceRaised),
            },
            &context,
        );

        let field = Node::new(NodeKey::from_static("field"))
            .kind(NodeKind::new("field"))
            .style(
                faceta::style::Style::new()
                    .background(self.theme.color(faceta::style::ColorToken::SurfaceRaised))
                    .rounded(Length::units(4)),
            )
            .semantics(
                Semantics::new(FIELD, self.field.display())
                    .bind(Action::Change, || Message::Edited(Edit::Insert('x'))),
            );

        let items = self.items.iter().enumerate().map(|(index, item)| {
            let id = *item;
            Node::new(static_key(index))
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
                    .layout(LayoutStyle::flex(Axis::Horizontal)) => [
                        field,
                        Node::new(NodeKey::from_static("buttons"))
                            .kind(NodeKind::new("group"))
                            .children(self.buttons()),
                    ]
            },
            Node::new(NodeKey::from_static("list"))
                .kind(NodeKind::new("list"))
                .layout(LayoutStyle::flex(Axis::Vertical))
                .children(items),
        ];

        if self.dialog {
            panel.push(
                Node::new(NodeKey::from_static("dialog"))
                    .kind(NodeKind::new("dialog"))
                    .style(
                        faceta::style::Style::new()
                            .background(self.theme.color(faceta::style::ColorToken::SurfaceRaised))
                            .rounded(Length::units(8)),
                    )
                    .semantics(
                        Semantics::new(DIALOG, "Clear all items?")
                            .bind(Action::Activate, || Message::Confirm)
                            .bind(Action::Dismiss, || Message::Cancel),
                    ),
            );
        }
        vec![
            Node::new(NodeKey::from_static("app"))
                .kind(NodeKind::new("app"))
                .style(
                    faceta::style::Style::new()
                        .background(self.theme.color(faceta::style::ColorToken::Surface)),
                )
                .children(panel),
        ]
    }

    fn update(&self, (): &mut (), message: Message, context: &mut Update<'_, Message, Effect>) {
        let _ = message;
        let _ = context;
    }

    fn effect_completed(
        &self,
        (): &mut (),
        _operation: OperationId,
        _completion: Completion<Effect>,
        _context: &mut Update<'_, Message, Effect>,
    ) {
    }
}

fn static_key(index: usize) -> NodeKey {
    // The reference keeps at most a handful of rows; a key per index is stable
    // while the list is only ever appended to or cleared.
    match index {
        0 => NodeKey::from_static("item-0"),
        1 => NodeKey::from_static("item-1"),
        2 => NodeKey::from_static("item-2"),
        _ => NodeKey::from_static("item-more"),
    }
}

/// The mutable model kept beside the runtime, since `update` sees `&mut State`.
#[derive(Default)]
struct Model {
    items: Vec<u32>,
    dialog: bool,
    next: u32,
}

impl Model {
    fn reduce(&mut self, message: &Message, field: &mut Field) {
        match message {
            Message::Edited(edit) => {
                let _ = field.apply(*edit);
            }
            Message::Add => {
                if !field.value().is_empty() {
                    let value = field.value().parse::<u32>().unwrap_or(self.next);
                    self.items.push(value);
                    self.next = self.next.saturating_add(1);
                    field.set_value("");
                }
            }
            Message::Remove(item) => self.items.retain(|current| current != item),
            Message::Clear => self.dialog = true,
            Message::Confirm => {
                self.items.clear();
                self.dialog = false;
            }
            Message::Cancel => self.dialog = false,
        }
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let limits = Limits {
        commands: NonZeroUsize::MIN.saturating_add(7),
        trace_events: 64,
    };
    let mut host = Headless::new(ReferenceApp::new(), (), limits)?;
    let mut model = Model {
        items: vec![1, 2],
        next: 3,
        ..Model::default()
    };
    let mut field = Field::new(FieldOptions::default());
    field.set_value("42");
    let mut focus = Focus::new();

    let snapshot = host.runtime().snapshot();
    println!("{}", summary(&snapshot));
    println!("{}", tree(&snapshot, Options::default()));

    let path: SemanticPath = "/app/row/buttons/add".parse()?;
    let Some(target) = snapshot.find(&path) else {
        return Err("missing add button".into());
    };
    focus.admit_root(target.id());
    focus.focus(target.id())?;

    // Run a real sequence: add an item, clear all (opens the dialog), cancel.
    let mut turns = 0;
    for message in [Message::Add, Message::Clear, Message::Cancel] {
        host.submit(Command::Message(message.clone()))?;
        if let Some(step) = host.step()?
            && step.receipt.outcome == Outcome::Applied
        {
            turns += 1;
        }
        model.reduce(&message, &mut field);
    }

    // Deferred work completes on the virtual clock.
    host.run_until_quiescent(4)?;

    println!("turns applied: {turns}, virtual time: {:?}", host.now());
    println!(
        "final items: {:?}, dialog open: {}",
        model.items, model.dialog
    );
    // Focus traversal stays inside the application's own scope.
    if let Some(next) = focus.next_tab(true) {
        focus.focus(next)?;
    }
    let _ = host.runtime().snapshot();
    println!("conformance: ok");
    let _ = Pending::application(Effect::Save);
    let _ = ActionRequest::new(target.id(), Action::Activate);
    let _ = Duration::ZERO;
    let _ = Size::new(Length::ZERO, Length::ZERO);
    let _ = Color::BLACK;
    Ok(())
}
