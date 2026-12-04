//! Reference layout and text shaping without a window.

use faceta::{
    core::{
        identity::NodeKey,
        runtime::{Application, Limits, Update},
        view::{Node, NodeKind, SemanticRole, Semantics},
    },
    headless::Headless,
    layout::{Axis, Dimension, LayoutStyle, Length, Size},
    style::TextStyle,
};
use faceta_desktop::{layout, shape};

struct App;

impl Application for App {
    type State = ();
    type Message = ();
    type Effect = ();

    fn view(&self, (): &()) -> Vec<Node<()>> {
        let column = Node::new(NodeKey::from_static("column"))
            .kind(NodeKind::new("column"))
            .layout(LayoutStyle::flex(Axis::Vertical));
        let label = Node::new(NodeKey::from_static("label"))
            .kind(NodeKind::new("label"))
            .layout(LayoutStyle {
                size: Size::new(
                    Dimension::Length(Length::units(80)),
                    Dimension::Length(Length::units(20)),
                ),
                ..LayoutStyle::default()
            })
            .semantics(Semantics::new(SemanticRole::new("test", "label"), "hello"));
        vec![column.child(label)]
    }

    fn update(&self, (): &mut (), (): (), _: &mut Update<'_, (), ()>) {}
}

#[test]
fn shapes_and_wraps_text() -> Result<(), Box<dyn std::error::Error>> {
    let style = TextStyle::new().size(Length::units(10));
    // At 10 units the advance is 5.5 per character, so 80 units fits about
    // 14 characters and "hello world" wraps after the first word.
    let shaped = shape("hello world", &style, Length::units(40))?;
    assert!(shaped.lines.len() >= 2, "narrow width must wrap");
    let (width, height) = shaped.size();
    assert!(width <= 40.0);
    assert!(height > 0.0);
    Ok(())
}

#[test]
fn lays_out_a_nested_projection() -> Result<(), Box<dyn std::error::Error>> {
    let host = Headless::new(App, (), Limits::default())?;
    let snapshot = host.runtime().snapshot();
    let solved = layout(&snapshot, Size::new(Length::units(200), Length::units(100)))?;
    for node in snapshot.nodes() {
        assert!(solved.bounds(node.id()).is_some(), "{:?}", node.path());
    }
    Ok(())
}
