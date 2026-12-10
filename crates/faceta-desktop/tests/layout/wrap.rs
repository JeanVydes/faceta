//! Does a box grow with the lines its text wraps into?

use faceta::{
    core::{
        identity::NodeKey,
        runtime::{Application, Limits, Update},
        view::{Node, SemanticRole, Semantics},
    },
    layout::{Axis, Dimension, LayoutStyle, Length, Size},
    style::TextStyle,
};
use faceta_desktop::layout;

struct Wrapped;

impl Application for Wrapped {
    type State = ();
    type Message = ();
    type Effect = ();

    fn view(&self, (): &()) -> Vec<Node<()>> {
        let long = "The server sends a heartbeat every 10 seconds, but stream.ts only reconnects on an error event.";
        // Sidebar-like: a fixed narrow width, stacked children with a gap.
        let rows = (0..4).map(|index| {
            let key = match index {
                0 => NodeKey::from_static("r0"),
                1 => NodeKey::from_static("r1"),
                2 => NodeKey::from_static("r2"),
                _ => NodeKey::from_static("r3"),
            };
            Node::new(key)
                .layout(LayoutStyle::flex(Axis::Horizontal).padding(Length::units(4)))
                .semantics(Semantics::new(SemanticRole::new("t", "label"), long))
        });
        vec![
            Node::new(NodeKey::from_static("sidebar"))
                .layout(
                    LayoutStyle::flex(Axis::Vertical)
                        .size(Size::new(
                            Dimension::Length(Length::units(268)),
                            Dimension::Fill,
                        ))
                        .padding(Length::units(10))
                        .gap(Length::units(2)),
                )
                .children(rows),
        ]
    }

    fn update(&self, (): &mut (), (): (), _: &mut Update<'_, (), ()>) {}
}

fn check(viewport: Size<Length>) -> Result<(), Box<dyn std::error::Error>> {
    let host = faceta::headless::Headless::new(Wrapped, (), Limits::default())?;
    let snapshot = host.runtime().snapshot();
    let solved = layout(&snapshot, viewport)?;

    let mut previous_bottom = -1.0_f32;
    for node in snapshot.nodes() {
        let bounds = solved.bounds(node.id()).ok_or("missing bounds")?;
        // Children never start before the previous sibling ends.
        assert!(
            bounds.y + 0.1 >= previous_bottom,
            "{} starts at {} before the previous row ends at {}",
            node.path(),
            bounds.y,
            previous_bottom
        );
        previous_bottom = bounds.y + bounds.size.height.get();
        let Some(semantics) = node.semantics() else {
            continue;
        };
        let style = node
            .style()
            .text
            .unwrap_or_else(|| TextStyle::new().size(Length::units(14)));
        let available = Length::new((bounds.size.width.get() - 8.0).max(1.0))?;
        let shaped = faceta_desktop::shape(semantics.name(), &style, available)?;
        let expected = shaped.line_height * shaped.lines.len() as f32;
        assert!(
            bounds.size.height.get() + 0.5 >= expected,
            "box {} is {} tall but its text needs {} lines ({})",
            node.path(),
            bounds.size.height.get(),
            shaped.lines.len(),
            expected
        );
    }
    Ok(())
}

#[test]
fn a_wrapped_label_solves_to_its_real_line_count() -> Result<(), Box<dyn std::error::Error>> {
    check(Size::new(Length::units(400), Length::units(700)))?;
    check(Size::new(Length::units(1400), Length::units(880)))?;
    Ok(())
}
