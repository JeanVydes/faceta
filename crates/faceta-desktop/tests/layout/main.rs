//! Reference layout and text shaping without a window.

mod incremental;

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
    // Real font metrics decide the break, so the width is just narrower than
    // the full line.
    let full = shape("hello world", &style, Length::units(10_000))?;
    let full_width = full.size().0;
    let half = Length::new(full_width / 2.0).map_err(|error| format!("{error:?}"))?;
    let shaped = shape("hello world", &style, half)?;
    assert!(shaped.lines.len() >= 2, "narrow width must wrap");
    let (width, height) = shaped.size();
    assert!(width <= full_width / 2.0 + 1.0);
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

#[test]
fn paint_only_changes_reuse_every_layout_box() -> Result<(), Box<dyn std::error::Error>> {
    use faceta::core::{
        runtime::{Command, Update},
        view::Node,
    };
    use faceta_desktop::LayoutCache;

    struct Styled;
    impl Application for Styled {
        type State = bool;
        type Message = ();
        type Effect = ();

        fn view(&self, highlighted: &bool) -> Vec<Node<()>> {
            let style = if *highlighted {
                faceta::style::Style::new().background(faceta::style::Color::BLACK)
            } else {
                faceta::style::Style::new()
            };
            vec![
                Node::new(NodeKey::from_static("panel")).style(style).child(
                    Node::new(NodeKey::from_static("label"))
                        .semantics(Semantics::new(SemanticRole::new("test", "label"), "hello")),
                ),
            ]
        }

        fn update(&self, state: &mut bool, (): (), _: &mut Update<'_, (), ()>) {
            *state = !*state;
        }
    }

    let mut host = Headless::new(Styled, false, Limits::default())?;
    let viewport = Size::new(Length::units(100), Length::units(100));
    let mut cache = LayoutCache::new();
    cache.solve(&host.runtime().snapshot(), viewport)?;

    host.submit(Command::Message(()))?;
    host.step()?;
    let snapshot = host.runtime().snapshot();
    let (_, work) = cache.solve(&snapshot, viewport)?;
    assert!(!work.solver_ran, "a paint-only change must not relayout");
    assert_eq!(work.computed, 0);
    assert_eq!(work.measured, 0);
    assert!(work.reused >= 2);
    Ok(())
}

#[test]
fn a_monospace_span_keeps_its_advances() -> Result<(), Box<dyn std::error::Error>> {
    use faceta::style::TextStyle;

    // A family the host has no font for must still shape with the registered
    // face instead of producing an empty run, which would measure as zero.
    let mono = TextStyle::new().size(Length::units(12)).family("monospace");
    let shaped = shape("const QUIET_MS = 25_000", &mono, Length::units(1_000))?;
    let line = shaped.lines.first().ok_or("missing line")?;
    assert!(!shaped.glyphs.is_empty(), "monospace shaped to nothing");
    assert!(line.width > 0.0, "monospace measured as zero width");

    let unknown = TextStyle::new()
        .size(Length::units(12))
        .family("no-such-family");
    let shaped = shape("hello", &unknown, Length::units(1_000))?;
    assert!(
        !shaped.glyphs.is_empty(),
        "an unknown family shaped to nothing"
    );
    Ok(())
}

#[test]
fn rich_text_measures_like_it_shapes() -> Result<(), Box<dyn std::error::Error>> {
    use faceta::style::{Color, TextStyle, Weight};

    // A paragraph whose spans mix sizes: measuring only the plain text at the
    // node's size would disagree with what the presenter draws.
    let spans = vec![
        (
            "plain ".to_owned(),
            TextStyle::new().size(Length::units(14)),
        ),
        (
            "code".to_owned(),
            TextStyle::new()
                .size(Length::units(24))
                .weight(Weight::Bold)
                .color(Color::rgb(200, 0, 0)),
        ),
    ];
    let plain = faceta_desktop::shape_rich(
        std::slice::from_ref(spans.first().ok_or("missing span")?),
        Length::units(500),
    )?;
    let rich = faceta_desktop::shape_rich(&spans, Length::units(500))?;
    assert!(
        rich.size().0 > plain.size().0,
        "the larger span must widen the line"
    );
    Ok(())
}

#[test]
fn a_text_box_is_as_tall_as_its_lines() -> Result<(), Box<dyn std::error::Error>> {
    use faceta::core::{
        identity::NodeKey,
        runtime::{Application, Limits, Update},
        view::{Node, NodeKind, SemanticRole, Semantics},
    };
    use faceta::style::Style;

    struct Code;
    impl Application for Code {
        type State = ();
        type Message = ();
        type Effect = ();
        fn view(&self, (): &()) -> Vec<Node<()>> {
            let mono = TextStyle::new().size(Length::units(12)).family("monospace");
            let lines = ["const QUIET_MS = 25_000", "function watchdog(stream) {"];
            let mut code = Node::new(NodeKey::from_static("code"))
                .kind(NodeKind::new("code"))
                .layout(
                    LayoutStyle::flex(Axis::Vertical)
                        .padding(Length::units(6))
                        .gap(Length::units(2)),
                )
                .style(Style::new().text(mono));
            for (index, line) in lines.iter().enumerate() {
                let key = if index == 0 {
                    NodeKey::from_static("ln-0")
                } else {
                    NodeKey::from_static("ln-1")
                };
                code = code.child(
                    Node::new(key)
                        .kind(NodeKind::new("line"))
                        .style(Style::new().text(mono))
                        .semantics(Semantics::new(
                            SemanticRole::new("reference", "line"),
                            *line,
                        )),
                );
            }
            vec![
                Node::new(NodeKey::from_static("root"))
                    .layout(LayoutStyle::flex(Axis::Vertical).size(Size::new(
                        Dimension::Length(Length::units(500)),
                        Dimension::Fill,
                    )))
                    .child(code),
            ]
        }
        fn update(&self, (): &mut (), (): (), _: &mut Update<'_, (), ()>) {}
    }

    let host = Headless::new(Code, (), Limits::default())?;
    let snapshot = host.runtime().snapshot();
    let solved = layout(&snapshot, Size::new(Length::units(500), Length::units(400)))?;
    let node = snapshot
        .find(&"/root/code/ln-0".parse()?)
        .ok_or("missing line node")?
        .id();
    let bounds = solved.bounds(node).ok_or("missing line bounds")?;
    assert!(
        bounds.size.height.get() > 0.0,
        "a code line collapsed to zero height"
    );
    let code = snapshot
        .find(&"/root/code".parse()?)
        .ok_or("missing code node")?
        .id();
    let code_bounds = solved.bounds(code).ok_or("missing code bounds")?;
    // Two lines plus the gap plus the padding on both sides.
    assert!(
        code_bounds.size.height.get() >= 2.0 * bounds.size.height.get(),
        "code box {} does not fit two lines of {}",
        code_bounds.size.height.get(),
        bounds.size.height.get()
    );
    Ok(())
}

#[test]
fn a_layout_change_invalidates_the_subtree() -> Result<(), Box<dyn std::error::Error>> {
    use faceta::core::{
        runtime::{Command, Update},
        view::Node,
    };
    use faceta_desktop::LayoutCache;

    struct Resizing;
    impl Application for Resizing {
        type State = bool;
        type Message = ();
        type Effect = ();

        fn view(&self, wide: &bool) -> Vec<Node<()>> {
            let width = if *wide { 50 } else { 10 };
            vec![
                Node::new(NodeKey::from_static("panel"))
                    .layout(LayoutStyle::flex(Axis::Vertical))
                    .child(
                        Node::new(NodeKey::from_static("label"))
                            .layout(LayoutStyle {
                                size: Size::new(
                                    Dimension::Length(Length::units(width)),
                                    Dimension::Length(Length::units(10)),
                                ),
                                ..LayoutStyle::default()
                            })
                            .semantics(Semantics::new(SemanticRole::new("test", "label"), "x")),
                    ),
            ]
        }

        fn update(&self, state: &mut bool, (): (), _: &mut Update<'_, (), ()>) {
            *state = !*state;
        }
    }

    let mut host = Headless::new(Resizing, false, Limits::default())?;
    let viewport = Size::new(Length::units(100), Length::units(100));
    let mut cache = LayoutCache::new();
    cache.solve(&host.runtime().snapshot(), viewport)?;

    host.submit(Command::Message(()))?;
    host.step()?;
    let snapshot = host.runtime().snapshot();
    let (solved, work) = cache.solve(&snapshot, viewport)?;
    let reference = layout(&snapshot, viewport)?;
    for (id, bounds) in reference.iter() {
        assert_eq!(solved.bounds(*id), Some(bounds), "incremental box differs");
    }
    assert!(work.solver_ran, "a layout change must run the solver");
    assert!(work.computed >= 1, "the resized subtree is recomputed");
    Ok(())
}

#[test]
fn a_filled_root_covers_the_viewport() -> Result<(), Box<dyn std::error::Error>> {
    use faceta::core::{
        identity::NodeKey,
        runtime::{Application, Limits, Update},
        view::Node,
    };
    use faceta_desktop::layout;

    struct Filled;
    impl Application for Filled {
        type State = ();
        type Message = ();
        type Effect = ();
        fn view(&self, (): &()) -> Vec<Node<()>> {
            vec![
                Node::new(NodeKey::from_static("root"))
                    .layout(
                        LayoutStyle::flex(Axis::Vertical)
                            .size(Size::new(Dimension::Fill, Dimension::Fill)),
                    )
                    .child(
                        Node::new(NodeKey::from_static("child")).layout(LayoutStyle {
                            size: Size::new(
                                Dimension::Length(Length::units(10)),
                                Dimension::Length(Length::units(10)),
                            ),
                            ..LayoutStyle::default()
                        }),
                    ),
            ]
        }
        fn update(&self, (): &mut (), (): (), _: &mut Update<'_, (), ()>) {}
    }

    let host = Headless::new(Filled, (), Limits::default())?;
    let viewport = Size::new(Length::units(300), Length::units(200));
    let solved = layout(&host.runtime().snapshot(), viewport)?;
    let root = host
        .runtime()
        .snapshot()
        .find(&"/root".parse()?)
        .map(|node| node.id())
        .ok_or("missing root")?;
    let bounds = solved.bounds(root).ok_or("missing bounds")?;
    assert_eq!(bounds.size.width.get(), 300.0, "root fills width");
    assert_eq!(bounds.size.height.get(), 200.0, "root fills height");
    Ok(())
}

#[test]
fn children_never_exceed_a_fixed_width_container() -> Result<(), Box<dyn std::error::Error>> {
    use faceta::core::{
        identity::NodeKey,
        runtime::{Application, Limits, Update},
        view::Node,
    };
    use faceta_desktop::layout;

    struct Long;
    impl Application for Long {
        type State = ();
        type Message = ();
        type Effect = ();
        fn view(&self, (): &()) -> Vec<Node<()>> {
            let child = Node::new(NodeKey::from_static("child")).semantics(Semantics::new(
                SemanticRole::new("test", "label"),
                "a very long label that should not overflow",
            ));
            vec![
                Node::new(NodeKey::from_static("sidebar"))
                    .layout(LayoutStyle::stack(1).size(Size::new(
                        Dimension::Length(Length::units(120)),
                        Dimension::Fill,
                    )))
                    .child(child),
            ]
        }
        fn update(&self, (): &mut (), (): (), _: &mut Update<'_, (), ()>) {}
    }

    let host = Headless::new(Long, (), Limits::default())?;
    let viewport = Size::new(Length::units(400), Length::units(200));
    let solved = layout(&host.runtime().snapshot(), viewport)?;
    let snapshot = host.runtime().snapshot();
    let sidebar = snapshot
        .find(&"/sidebar".parse()?)
        .map(|node| node.id())
        .ok_or("missing sidebar")?;
    let child = snapshot
        .find(&"/sidebar/child".parse()?)
        .map(|node| node.id())
        .ok_or("missing child")?;
    let parent = solved
        .bounds(sidebar)
        .ok_or("missing sidebar bounds")?
        .size
        .width
        .get();
    let nested = solved
        .bounds(child)
        .ok_or("missing child bounds")?
        .size
        .width
        .get();
    assert!(nested <= parent, "child {nested} exceeds parent {parent}");
    Ok(())
}

#[test]
fn overflowing_text_ends_with_an_ellipsis() -> Result<(), Box<dyn std::error::Error>> {
    use faceta::style::{TextOverflow, Wrap};

    let style = TextStyle::new()
        .size(Length::units(14))
        .wrap(Wrap::None)
        .overflow(TextOverflow::Ellipsis);
    let text = "Sidebar shows stale session titles";
    let full = shape(text, &style, Length::units(10_000))?;
    let width = full.size().0;
    let narrow = Length::new(width / 2.0).map_err(|error| format!("{error:?}"))?;
    let shaped = shape(text, &style, narrow)?;

    assert_eq!(shaped.lines.len(), 1, "a shortened line never wraps");
    let line = shaped.lines.first().ok_or("missing line")?;
    assert!(line.text.ends_with('…'), "got {:?}", line.text);
    assert!(line.text.len() < text.len(), "something was cut");
    assert!(line.width <= narrow.get() + 1.0, "{} fits", line.width);

    // With room to spare the text is untouched.
    let roomy = shape(text, &style, Length::units(10_000))?;
    assert_eq!(
        roomy.lines.first().map(|line| line.text.as_str()),
        Some(text)
    );
    Ok(())
}

#[test]
fn rich_spans_keep_their_own_styles() -> Result<(), Box<dyn std::error::Error>> {
    use faceta::style::{Color, TextStyle, Weight};

    let spans = vec![
        (
            "plain ".to_owned(),
            TextStyle::new().size(Length::units(14)),
        ),
        (
            "bold".to_owned(),
            TextStyle::new()
                .size(Length::units(14))
                .weight(Weight::Bold),
        ),
        (
            " code".to_owned(),
            TextStyle::new()
                .size(Length::units(12))
                .color(Color::rgb(200, 0, 0)),
        ),
    ];
    let shaped = faceta_desktop::shape_rich(&spans, Length::units(500))?;
    assert_eq!(shaped.lines.len(), 1);
    assert!(!shaped.glyphs.is_empty());
    // Distinct spans must produce distinct style indices, otherwise the
    // painter could not color them differently.
    let indices: std::collections::BTreeSet<_> = shaped
        .glyphs
        .iter()
        .map(|glyph| glyph.style_index)
        .collect();
    assert!(indices.len() >= 2, "got {indices:?}");
    assert_eq!(
        faceta_desktop::color_brush(Color::rgb(1, 2, 3)),
        [1, 2, 3, 255]
    );
    Ok(())
}

#[test]
fn a_scrolled_container_shifts_and_clips_its_children() -> Result<(), Box<dyn std::error::Error>> {
    use faceta::core::{
        identity::NodeKey,
        runtime::{Application, Limits, Update},
        view::Node,
    };
    use faceta_desktop::layout;

    struct Scrolled;
    impl Application for Scrolled {
        type State = ();
        type Message = ();
        type Effect = ();
        fn view(&self, (): &()) -> Vec<Node<()>> {
            let rows = (0..5).map(|index| {
                let key = match index {
                    0 => NodeKey::from_static("r0"),
                    1 => NodeKey::from_static("r1"),
                    2 => NodeKey::from_static("r2"),
                    3 => NodeKey::from_static("r3"),
                    _ => NodeKey::from_static("r4"),
                };
                Node::new(key).layout(LayoutStyle {
                    size: Size::new(Dimension::Fill, Dimension::Length(Length::units(20))),
                    ..LayoutStyle::default()
                })
            });
            vec![
                Node::new(NodeKey::from_static("viewport"))
                    .layout(
                        LayoutStyle::flex(Axis::Vertical)
                            .size(Size::new(
                                Dimension::Length(Length::units(100)),
                                Dimension::Length(Length::units(40)),
                            ))
                            // Scrolled down by one row.
                            .scrolling(Size::new(0.0, 20.0)),
                    )
                    .children(rows),
            ]
        }
        fn update(&self, (): &mut (), (): (), _: &mut Update<'_, (), ()>) {}
    }

    let host = Headless::new(Scrolled, (), Limits::default())?;
    let viewport = Size::new(Length::units(400), Length::units(400));
    let solved = layout(&host.runtime().snapshot(), viewport)?;
    let snapshot = host.runtime().snapshot();
    let row = |path: &str| -> Result<faceta::layout::Bounds, Box<dyn std::error::Error>> {
        let node = snapshot.find(&path.parse()?).ok_or("missing row")?.id();
        solved
            .bounds(node)
            .copied()
            .ok_or_else(|| "missing bounds".into())
    };

    // The first row scrolled fully out of view is clipped to zero height.
    assert_eq!(row("/viewport/r0")?.size.height.get(), 0.0);
    // The second row is now at the top of the viewport.
    assert_eq!(row("/viewport/r1")?.y, 0.0);
    // The last row is partially visible, clipped at the viewport bottom.
    let last = row("/viewport/r4")?;
    assert!(last.y + last.size.height.get() <= 40.0, "{last:?}");
    Ok(())
}
