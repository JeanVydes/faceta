//! Author components, scoped context, and the declarative macro.

use faceta::{
    core::{
        component::{Component, Context},
        identity::NodeKey,
        runtime::{Application, Limits, Update},
        view::{Action, Node, NodeKind, SemanticRole, Semantics},
    },
    headless::Headless,
    layout::{Axis, LayoutStyle},
    style::{Color, Length, Style},
    view,
};

const BUTTON: SemanticRole = SemanticRole::new("fixture.components", "button");

/// A component with props and children, defined by the application.
struct Button {
    key: NodeKey,
    label: String,
    on_press: Action,
}

impl Component for Button {
    type Message = ();

    fn view(&self, context: &Context) -> Node<Self::Message> {
        let accent = context
            .get::<Color>()
            .copied()
            .unwrap_or(Color::rgb(37, 99, 235));
        Node::new(self.key.clone())
            .kind(NodeKind::new("button"))
            .layout(LayoutStyle::flex(Axis::Horizontal).padding(Length::units(4)))
            .style(Style::new().background(accent))
            .semantics(Semantics::new(BUTTON, self.label.clone()).bind(self.on_press, || ()))
    }
}

fn key(name: &str) -> Result<NodeKey, Box<dyn std::error::Error>> {
    Ok(name.parse()?)
}

#[test]
fn a_component_reads_context_and_returns_a_node() -> Result<(), Box<dyn std::error::Error>> {
    let button = Button {
        key: key("button")?,
        label: "Save".to_owned(),
        on_press: Action::Activate,
    };
    let mut context = Context::new();
    let plain = faceta::core::component::render(&button, &context);
    assert_eq!(plain.child_count(), 0);

    context.provide(Color::rgb(1, 2, 3));
    let themed = faceta::core::component::render(&button, &context);
    assert_eq!(themed.child_count(), 0);
    Ok(())
}

#[test]
fn context_is_scoped_and_shadowed() -> Result<(), Box<dyn std::error::Error>> {
    let mut context = Context::new();
    context.provide(1_u32);
    assert_eq!(context.get::<u32>(), Some(&1));

    let inner = context.scope(|inner| inner.get::<u32>().copied());
    assert_eq!(inner, Some(1));

    let shadowed = context.with(2_u32, |inner| inner.get::<u32>().copied());
    assert_eq!(shadowed, Some(2));
    // The inner scope does not leak.
    assert_eq!(context.get::<u32>(), Some(&1));
    assert_eq!(context.get::<String>(), None);
    Ok(())
}

#[test]
fn the_view_macro_composes_children() {
    let tree: Node<()> = view! {
        Node::new(NodeKey::from_static("root")) => [
            Node::new(NodeKey::from_static("a")),
            Node::new(NodeKey::from_static("b")),
        ]
    };
    assert_eq!(tree.child_count(), 2);

    let single: Node<()> = view!(Node::new(NodeKey::from_static("only")));
    assert_eq!(single.child_count(), 0);
}

#[test]
fn components_compose_into_a_runtime_view() -> Result<(), Box<dyn std::error::Error>> {
    struct App {
        button: Button,
    }

    impl Application for App {
        type State = ();
        type Message = ();
        type Effect = ();

        fn view(&self, (): &()) -> Vec<Node<()>> {
            let context = Context::new();
            vec![
                Node::new(NodeKey::from_static("panel"))
                    .kind(NodeKind::new("panel"))
                    .child(faceta::core::component::render(&self.button, &context)),
            ]
        }

        fn update(&self, (): &mut (), (): (), _: &mut Update<'_, (), ()>) {}
    }

    let app = App {
        button: Button {
            key: key("button")?,
            label: "Save".to_owned(),
            on_press: Action::Activate,
        },
    };
    let host = Headless::new(app, (), Limits::default())?;
    let snapshot = host.runtime().snapshot();
    let button = snapshot
        .find(&"/panel/button".parse()?)
        .ok_or("missing composed button")?;
    assert_eq!(
        button.semantics().map(|semantics| semantics.role()),
        Some(BUTTON)
    );
    Ok(())
}
