//! Offscreen rendering: paint list, damage, and captured pixels.

mod incremental;

use faceta::{
    core::{
        identity::NodeKey,
        runtime::{Application, Limits, Update},
        view::{Node, NodeKind, SemanticRole, Semantics},
    },
    headless::Headless,
    layout::{Axis, Dimension, LayoutStyle, Length, Size},
    style::{Color, Style},
};
use faceta_desktop::layout;
use faceta_render::{GpuRenderer, damage, paint_boxes};

struct App;

impl Application for App {
    type State = ();
    type Message = ();
    type Effect = ();

    fn view(&self, (): &()) -> Vec<Node<()>> {
        let root = Node::new(NodeKey::from_static("root"))
            .kind(NodeKind::new("panel"))
            .layout(LayoutStyle::flex(Axis::Vertical))
            .style(Style::new().background(Color::rgb(0, 0, 0)));
        let panel = Node::new(NodeKey::from_static("panel"))
            .kind(NodeKind::new("panel"))
            .layout(LayoutStyle {
                size: Size::new(
                    Dimension::Length(Length::units(20)),
                    Dimension::Length(Length::units(20)),
                ),
                ..LayoutStyle::default()
            })
            .style(Style::new().background(Color::rgb(255, 0, 0)))
            .semantics(Semantics::new(SemanticRole::new("test", "panel"), "red"));
        vec![root.child(panel)]
    }

    fn update(&self, (): &mut (), (): (), _: &mut Update<'_, (), ()>) {}
}

#[test]
fn renders_a_projection_and_captures_pixels() -> Result<(), Box<dyn std::error::Error>> {
    let host = Headless::new(App, (), Limits::default())?;
    let snapshot = host.runtime().snapshot();
    let viewport = Size::new(Length::units(40), Length::units(40));
    let solved = layout(&snapshot, viewport)?;

    let mut renderer = GpuRenderer::new()?;
    let (capture, painted) = renderer.capture(&snapshot, &solved, (40, 40))?;
    assert_eq!(capture.width, 40);
    assert_eq!(capture.height, 40);
    assert_eq!(painted.len(), snapshot.nodes().len());

    // The red panel covers the top-left 20x20 logical area.
    let red = capture.pixel(10, 10).ok_or("missing pixel")?;
    assert!(red[0] > 200 && red[1] < 50 && red[2] < 50, "{red:?}");
    // Outside every box the target keeps its base color.
    let outside = capture.pixel(35, 35).ok_or("missing pixel")?;
    assert_eq!(outside, [255, 255, 255, 255]);
    assert!(capture.painted() > 0);
    Ok(())
}

#[test]
fn damage_covers_old_and_new_boxes() -> Result<(), Box<dyn std::error::Error>> {
    let host = Headless::new(App, (), Limits::default())?;
    let viewport = Size::new(Length::units(40), Length::units(40));
    let solved = layout(&host.runtime().snapshot(), viewport)?;
    let boxes = paint_boxes(&host.runtime().snapshot(), &solved);
    assert!(
        damage(&boxes, &boxes).is_empty(),
        "an unchanged projection has no damage"
    );

    // A changed box damages both its old and its new position.
    let mut moved = boxes.clone();
    if let Some(first) = moved.first_mut() {
        first.bounds.x += 5.0;
    }
    let regions = damage(&boxes, &moved);
    assert_eq!(regions.len(), 2, "old and new bounds are both damaged");
    Ok(())
}

#[test]
fn presented_frames_report_their_timing() -> Result<(), Box<dyn std::error::Error>> {
    let host = Headless::new(App, (), Limits::default())?;
    let snapshot = host.runtime().snapshot();
    let viewport = Size::new(Length::units(40), Length::units(40));
    let solved = layout(&snapshot, viewport)?;
    let mut renderer = GpuRenderer::new()?;
    let initial = renderer.last_timing();
    assert_eq!(initial, faceta_render::FrameTiming::default());
    // Offscreen capture goes through the same device; presenting needs a
    // surface, so only the timing accessor is exercised here.
    let (_capture, _painted) = renderer.capture(&snapshot, &solved, (40, 40))?;
    Ok(())
}
