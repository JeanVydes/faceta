//! Offscreen rendering: paint list, damage, and captured pixels.
//!
//! Each test creates its own GPU device, so they run one at a time.

mod fragments;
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
fn a_one_sided_border_paints_only_that_side() -> Result<(), Box<dyn std::error::Error>> {
    use faceta::core::view::Bounds;
    use faceta_render::Painted;

    let host = Headless::new(App, (), Limits::default())?;
    let snapshot = host.runtime().snapshot();
    let node = snapshot.nodes().first().ok_or("missing node")?.id();
    let solved = layout(&snapshot, Size::new(Length::units(40), Length::units(40)))?;
    let mut renderer = GpuRenderer::new()?;

    // A 30x30 box with a 2-unit top border and nothing on the other sides.
    // It is wider than the fixture's red panel, so the right edge is checkable.
    let boxed = Painted {
        node,
        bounds: Bounds {
            x: 0.0,
            y: 0.0,
            size: Size::new(Length::units(30), Length::units(30)),
        },
        // A white fill makes every non-stroked side checkable against the
        // black root behind it.
        background: Some(Color::rgb(255, 255, 255)),
        border: Some(faceta::style::Border::sides(
            faceta::style::Insets::new(Length::units(2), Length::ZERO, Length::ZERO, Length::ZERO),
            Color::rgb(0, 0, 0),
        )),
        radius: faceta::style::Insets::default(),
        opacity: 1.0,
        shadows: Vec::new(),
        gradient: None,
        clips: false,
    };
    let (capture, _) = renderer.capture_custom(
        &snapshot,
        &solved,
        (40, 40),
        &[],
        &[],
        std::slice::from_ref(&boxed),
    )?;

    // The top edge is stroked; the bottom and the right side stay clear.
    assert_eq!(capture.pixel(10, 0), Some([0, 0, 0, 255]));
    assert_eq!(capture.pixel(10, 29), Some([255, 255, 255, 255]));
    assert_eq!(capture.pixel(29, 10), Some([255, 255, 255, 255]));
    Ok(())
}

#[test]
fn presentation_prefers_a_non_srgb_surface_format() {
    use faceta_render::present_format;
    use wgpu::TextureFormat;

    // Vello writes sRGB-encoded bytes, so an sRGB target would encode them a
    // second time and wash the colors out.
    let formats = [TextureFormat::Bgra8UnormSrgb, TextureFormat::Bgra8Unorm];
    assert_eq!(present_format(&formats), Some(TextureFormat::Bgra8Unorm));
    let formats = [TextureFormat::Rgba8UnormSrgb];
    assert_eq!(
        present_format(&formats),
        Some(TextureFormat::Rgba8UnormSrgb)
    );
    assert_eq!(present_format(&[]), None);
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

#[test]
fn text_glyphs_are_rasterized_into_the_capture() -> Result<(), Box<dyn std::error::Error>> {
    use faceta::style::TextStyle;
    use faceta_render::TextRun;

    let host = Headless::new(App, (), Limits::default())?;
    let snapshot = host.runtime().snapshot();
    let viewport = Size::new(Length::units(200), Length::units(60));
    let solved = layout(&snapshot, viewport)?;

    let style = TextStyle::new().size(Length::units(24));
    let shaped = faceta_desktop::shape("Hg", &style, Length::units(200))?;
    assert!(!shaped.glyphs.is_empty(), "shaping produced no glyphs");
    let font = shaped.font.clone().ok_or("missing shaped font")?;
    let run = TextRun {
        font,
        size: 24.0,
        color: Color::rgb(0, 0, 0),
        glyphs: shaped
            .glyphs
            .iter()
            .map(|glyph| (glyph.id, glyph.x, glyph.y))
            .collect(),
        origin: (4.0, 4.0),
    };

    let mut renderer = GpuRenderer::new()?;
    let (plain, _) = renderer.capture(&snapshot, &solved, (200, 60))?;
    let (with_text, _) = renderer.capture_with(&snapshot, &solved, (200, 60), &[run])?;
    assert_ne!(plain, with_text, "drawing glyphs must change pixels");
    assert!(with_text.painted() >= plain.painted());
    Ok(())
}

#[test]
fn culling_keeps_only_intersecting_boxes() -> Result<(), Box<dyn std::error::Error>> {
    use faceta::core::view::Bounds;
    use faceta_render::cull;

    let host = Headless::new(App, (), Limits::default())?;
    let viewport = Size::new(Length::units(40), Length::units(40));
    let solved = layout(&host.runtime().snapshot(), viewport)?;
    let boxes = paint_boxes(&host.runtime().snapshot(), &solved);

    let visible = cull(
        &boxes,
        Bounds {
            x: 0.0,
            y: 0.0,
            size: Size::new(Length::units(10), Length::units(10)),
        },
    );
    assert_eq!(visible.len(), boxes.len(), "the panel starts at the origin");

    let offscreen = cull(
        &boxes,
        Bounds {
            x: 500.0,
            y: 500.0,
            size: Size::new(Length::units(10), Length::units(10)),
        },
    );
    assert!(offscreen.is_empty(), "nothing intersects a far viewport");
    Ok(())
}

#[test]
fn vector_shapes_are_rasterized() -> Result<(), Box<dyn std::error::Error>> {
    use faceta::icon::Path;

    let host = Headless::new(App, (), Limits::default())?;
    let snapshot = host.runtime().snapshot();
    let viewport = Size::new(Length::units(40), Length::units(40));
    let solved = layout(&snapshot, viewport)?;
    let mut renderer = GpuRenderer::new()?;

    // A filled circle in the top-left quadrant.
    let circle = Path::arc((20.0, 20.0), 15.0, 0.0, std::f32::consts::TAU);
    let filled = faceta_render::Shape::from_path(&circle, (0.0, 0.0), Color::rgb(0, 128, 255), 0.0);
    let (plain, _) = renderer.capture(&snapshot, &solved, (40, 40))?;
    let (with_shape, _) = renderer.capture_scene(&snapshot, &solved, (40, 40), &[], &[filled])?;
    assert_ne!(plain, with_shape, "drawing a shape must change pixels");

    // The center of the circle takes its color, the corner does not.
    let center = with_shape.pixel(20, 20).ok_or("missing pixel")?;
    assert!(center[2] > 200 && center[0] < 60, "{center:?}");
    let corner = with_shape.pixel(2, 38).ok_or("missing pixel")?;
    assert_eq!(corner, [255, 255, 255, 255]);
    Ok(())
}

#[test]
fn gradients_with_many_stops_and_any_angle_are_rasterized() -> Result<(), Box<dyn std::error::Error>>
{
    use faceta::style::{Gradient, Insets, Stop};

    let host = Headless::new(App, (), Limits::default())?;
    let snapshot = host.runtime().snapshot();
    let viewport = Size::new(Length::units(40), Length::units(40));
    let solved = layout(&snapshot, viewport)?;
    let mut renderer = GpuRenderer::new()?;

    // Three stops at a non-trivial angle.
    let gradient = Gradient::linear(
        135.0,
        vec![
            Stop {
                at: 0.0,
                color: Color::rgb(255, 0, 0),
            },
            Stop {
                at: 0.5,
                color: Color::rgb(0, 255, 0),
            },
            Stop {
                at: 1.0,
                color: Color::rgb(0, 0, 255),
            },
        ],
    );
    let painted = faceta_render::Painted {
        node: snapshot.nodes().first().ok_or("missing node")?.id(),
        bounds: faceta_core::view::Bounds {
            x: 0.0,
            y: 0.0,
            size: Size::new(Length::units(40), Length::units(40)),
        },
        background: None,
        border: None,
        radius: Insets::default(),
        opacity: 1.0,
        shadows: Vec::new(),
        gradient: Some(gradient),
        clips: false,
    };
    let (plain, _) = renderer.capture(&snapshot, &solved, (40, 40))?;
    let (with_gradient, _) =
        renderer.capture_custom(&snapshot, &solved, (40, 40), &[], &[], &[painted])?;
    assert_ne!(plain, with_gradient, "a gradient must change pixels");
    // The two ends of the gradient differ, which proves more than one stop.
    let corner = with_gradient.pixel(2, 2).ok_or("missing pixel")?;
    let opposite = with_gradient.pixel(37, 37).ok_or("missing pixel")?;
    assert_ne!(corner, opposite, "{corner:?} vs {opposite:?}");
    Ok(())
}
