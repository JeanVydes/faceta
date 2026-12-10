//! One solved layout shared by routing and painting.

use faceta::{
    core::{
        identity::NodeKey,
        runtime::{Application, Limits, Update},
        view::{Action, Node, NodeKind, SemanticRole, Semantics},
    },
    headless::Headless,
    layout::{Axis, LayoutStyle, Length, Size},
};
use faceta_desktop::FrameCache;

struct App;

impl Application for App {
    type State = ();
    type Message = ();
    type Effect = ();

    fn view(&self, (): &()) -> Vec<Node<()>> {
        let button = |name: &'static str, height: u16| {
            Node::new(NodeKey::from_static(name))
                .kind(NodeKind::new("button"))
                .layout(LayoutStyle::flex(Axis::Vertical).size(Size::new(
                    faceta::layout::Dimension::Length(Length::units(100)),
                    faceta::layout::Dimension::Length(Length::units(height)),
                )))
                .semantics(
                    Semantics::new(SemanticRole::new("test", "button"), name)
                        .bind(Action::Activate, || ()),
                )
        };
        vec![
            Node::new(NodeKey::from_static("root"))
                .kind(NodeKind::new("panel"))
                .layout(LayoutStyle::flex(Axis::Vertical))
                .child(button("first", 20))
                .child(
                    // A plain box with no actions: it must not be a hit area.
                    Node::new(NodeKey::from_static("decor"))
                        .kind(NodeKind::new("decor"))
                        .layout(LayoutStyle::flex(Axis::Vertical).size(Size::new(
                            faceta::layout::Dimension::Length(Length::units(100)),
                            faceta::layout::Dimension::Length(Length::units(20)),
                        ))),
                )
                .child(button("second", 20)),
        ]
    }

    fn update(&self, (): &mut (), (): (), _: &mut Update<'_, (), ()>) {}
}

fn viewport() -> Size<Length> {
    Size::new(Length::units(200), Length::units(200))
}

#[test]
fn hit_areas_only_include_actionable_nodes() -> Result<(), Box<dyn std::error::Error>> {
    let host = Headless::new(App, (), Limits::default())?;
    let snapshot = host.runtime().snapshot();
    let mut cache = FrameCache::new();
    let frame = cache.solve(&snapshot, viewport())?;

    // Two buttons have actions; the decorative box does not.
    assert_eq!(frame.areas().len(), 2, "{:?}", frame.areas());
    let first = frame.node_at(10.0, 5.0).ok_or("no node on the first row")?;
    let area = frame.areas().first().ok_or("missing area")?;
    assert_eq!(first, area.node);
    // The decorative row answers with nothing.
    assert_eq!(frame.node_at(10.0, 25.0), None);
    Ok(())
}

#[test]
fn an_unchanged_projection_keeps_the_solved_frame() -> Result<(), Box<dyn std::error::Error>> {
    let host = Headless::new(App, (), Limits::default())?;
    let snapshot = host.runtime().snapshot();
    let mut cache = FrameCache::new();
    let first = cache.solve(&snapshot, viewport())?;
    let boxes = first.result().clone();
    let second = cache.solve(&snapshot, viewport())?;
    // The same revision and viewport return the cached solve, box for box.
    for (node, bounds) in boxes.iter() {
        assert_eq!(second.result().bounds(*node), Some(bounds));
    }
    Ok(())
}

#[test]
fn a_new_viewport_resolves_again() -> Result<(), Box<dyn std::error::Error>> {
    let host = Headless::new(App, (), Limits::default())?;
    let snapshot = host.runtime().snapshot();
    let mut cache = FrameCache::new();
    let narrow = cache.solve(&snapshot, viewport())?;
    let root = snapshot.nodes().first().ok_or("missing root")?.id();
    let before = narrow.bounds(root).ok_or("missing bounds")?;
    let wide = Size::new(Length::units(300), Length::units(200));
    let resized = cache.solve(&snapshot, wide)?;
    let after = resized.bounds(root).ok_or("missing bounds")?;
    assert_eq!(before.size.width.get(), 200.0);
    assert_eq!(after.size.width.get(), 300.0);
    Ok(())
}
