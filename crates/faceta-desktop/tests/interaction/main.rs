//! Dispatch, IME composition, and accessible projection.

mod frame;
mod overlay;
mod router;
mod scroll;

use faceta::core::interaction::Focus;
use faceta::{
    core::{
        identity::NodeKey,
        runtime::{Application, Limits, Update},
        view::{Action, Node, NodeKind, SemanticRole, Semantics},
    },
    headless::Headless,
};
use faceta_desktop::{
    Composition, Direction, Dispatch, EditIntent, InputEvent, Intent, Key, Modifiers, Source,
    from_input, project, tab,
};

struct App;

impl Application for App {
    type State = ();
    type Message = ();
    type Effect = ();

    fn view(&self, (): &()) -> Vec<Node<()>> {
        let button = Node::new(NodeKey::from_static("button"))
            .kind(NodeKind::new("button"))
            .semantics(
                Semantics::new(SemanticRole::new("test", "button"), "Press")
                    .bind(Action::Activate, || ()),
            );
        let secret = Node::new(NodeKey::from_static("secret"))
            .kind(NodeKind::new("field"))
            .semantics(Semantics::new(SemanticRole::new("test", "field"), "1234").sensitive(true));
        vec![
            Node::new(NodeKey::from_static("root"))
                .kind(NodeKind::new("panel"))
                .children([button, secret]),
        ]
    }

    fn update(&self, (): &mut (), (): (), _: &mut Update<'_, (), ()>) {}
}

#[test]
fn input_maps_to_intents() {
    let focus = Focus::new();
    let enter = InputEvent::KeyPressed {
        key: Key::Enter,
        modifiers: Modifiers::default(),
    };
    assert_eq!(from_input(&enter, &focus), Some(Intent::Activate));
    let tab_shift = InputEvent::KeyPressed {
        key: Key::Tab,
        modifiers: Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    };
    assert_eq!(
        from_input(&tab_shift, &focus),
        Some(Intent::Tab(Direction::Backward))
    );
    let character = InputEvent::KeyPressed {
        key: Key::Character('ñ'),
        modifiers: Modifiers::default(),
    };
    assert_eq!(
        from_input(&character, &focus),
        Some(Intent::Edit(EditIntent::Insert('ñ')))
    );
    let shortcut = InputEvent::KeyPressed {
        key: Key::Character('c'),
        modifiers: Modifiers {
            control: true,
            ..Modifiers::default()
        },
    };
    assert_eq!(from_input(&shortcut, &focus), None);
}

#[test]
fn tab_moves_focus_through_the_order() -> Result<(), Box<dyn std::error::Error>> {
    let host = Headless::new(App, (), Limits::default())?;
    let snapshot = host.runtime().snapshot();
    let first = snapshot
        .find(&"/root/button".parse()?)
        .ok_or("missing button")?
        .id();
    let second = snapshot
        .find(&"/root/secret".parse()?)
        .ok_or("missing secret")?
        .id();
    let mut focus = Focus::new();
    focus.admit_root(first);
    focus.admit_root(second);
    assert_eq!(tab(&mut focus, Direction::Forward), Some(first));
    assert_eq!(tab(&mut focus, Direction::Forward), Some(second));
    assert_eq!(tab(&mut focus, Direction::Forward), Some(first));
    assert_eq!(tab(&mut focus, Direction::Backward), Some(second));
    Ok(())
}

#[test]
fn an_agent_dispatch_targets_one_node() -> Result<(), Box<dyn std::error::Error>> {
    let host = Headless::new(App, (), Limits::default())?;
    let snapshot = host.runtime().snapshot();
    let node = snapshot
        .find(&"/root/button".parse()?)
        .ok_or("missing button")?
        .id();
    let dispatch = Dispatch::new(Source::Agent, Intent::ActivateNode(node));
    let request = dispatch.request(node, snapshot.revision());
    assert!(request.is_some());
    let edit = Dispatch::new(Source::Input, Intent::Edit(EditIntent::Home));
    assert!(edit.request(node, snapshot.revision()).is_none());
    Ok(())
}

#[test]
fn caret_geometry_follows_the_text() -> Result<(), Box<dyn std::error::Error>> {
    let style = faceta::style::TextStyle::new().size(faceta::layout::Length::units(14));
    let width = faceta::layout::Length::units(200);
    let start = faceta_desktop::caret("hello", &style, width, 0)?;
    let middle = faceta_desktop::caret("hello", &style, width, 2)?;
    let end = faceta_desktop::caret("hello", &style, width, 5)?;
    assert!(
        start.x < middle.x && middle.x < end.x,
        "{start:?} {middle:?} {end:?}"
    );
    assert!(start.height > 0.0);
    // A multibyte offset is clamped to the text length.
    let wide = faceta_desktop::caret("漢字", &style, width, 99)?;
    assert!(wide.x > 0.0);
    Ok(())
}

#[test]
fn preedit_geometry_spans_the_composition() -> Result<(), Box<dyn std::error::Error>> {
    let style = faceta::style::TextStyle::new().size(faceta::layout::Length::units(14));
    let width = faceta::layout::Length::units(200);
    let mut composition = Composition::new();
    composition.set_enabled(true);
    let caret_only = composition.geometry("ab", 1, &style, width)?;
    composition.update("にほ");
    let with_preedit = composition.geometry("ab", 1, &style, width)?;
    assert!(with_preedit.width >= caret_only.width);
    assert_eq!(with_preedit.y, caret_only.y);
    Ok(())
}

#[test]
fn composition_keeps_confirmed_text_until_commit() {
    let mut composition = Composition::new();
    composition.set_enabled(true);
    composition.update("に");
    assert_eq!(composition.preedit(), "に");
    assert_eq!(composition.commit(""), None);
    composition.update("にほ");
    assert_eq!(composition.commit("日本"), Some("日本".to_owned()));
    assert_eq!(composition.preedit(), "");
}

#[test]
fn a_disabled_or_cancelled_composition_inserts_nothing() {
    let mut composition = Composition::new();
    composition.update("ignored");
    assert_eq!(composition.commit("x"), None);
    composition.set_enabled(true);
    composition.update("abc");
    composition.cancel();
    assert_eq!(composition.preedit(), "");
    assert_eq!(composition.commit("abc"), Some("abc".to_owned()));
}

#[test]
fn accesskit_update_has_one_root_and_keeps_redaction() -> Result<(), Box<dyn std::error::Error>> {
    let host = Headless::new(App, (), Limits::default())?;
    let update = faceta_desktop::tree_update(&host.runtime().snapshot());
    let root = update.tree.as_ref().ok_or("missing tree")?.root;
    assert_eq!(update.focus, root);
    assert_eq!(update.tree_id, accesskit::TreeId::ROOT);
    assert_eq!(update.nodes.first().map(|(id, _)| *id), Some(root));
    let names: Vec<_> = update
        .nodes
        .iter()
        .filter_map(|(_, node)| node.label())
        .collect();
    assert!(names.contains(&"Press"));
    assert!(names.contains(&"[redacted]"));
    assert!(!names.contains(&"1234"));
    Ok(())
}

#[test]
fn accesskit_update_carries_real_bounds_and_focus() -> Result<(), Box<dyn std::error::Error>> {
    let host = Headless::new(App, (), Limits::default())?;
    let snapshot = host.runtime().snapshot();
    let viewport = faceta::layout::Size::new(
        faceta::layout::Length::units(100),
        faceta::layout::Length::units(100),
    );
    let solved = faceta_desktop::layout(&snapshot, viewport)?;
    let button = snapshot
        .find(&"/root/button".parse()?)
        .ok_or("missing button")?
        .id();
    let update = faceta_desktop::tree_update_with(&snapshot, &|id| solved.bounds(id).copied());
    assert_eq!(update.focus, accesskit::NodeId(0));
    let button_node = update
        .nodes
        .iter()
        .find(|(id, _)| *id == accesskit::NodeId(button.accesskit_id()))
        .map(|(_, node)| node);
    let Some(node) = button_node else {
        return Err("button missing from the tree".into());
    };
    let bounds = node.bounds().ok_or("button has no bounds")?;
    assert!(bounds.x1 > bounds.x0 && bounds.y1 > bounds.y0, "{bounds:?}");

    let focused = faceta_desktop::focused_tree(&snapshot, &|_| None, Some(button));
    assert_eq!(focused.focus, accesskit::NodeId(button.accesskit_id()));
    Ok(())
}

#[test]
fn accessible_projection_redacts_sensitive_names() -> Result<(), Box<dyn std::error::Error>> {
    let host = Headless::new(App, (), Limits::default())?;
    let snapshot = host.runtime().snapshot();
    let elements = project(&snapshot);
    assert_eq!(elements.len(), 2);
    let button = elements
        .iter()
        .find(|element| element.role == "test.button");
    assert!(matches!(button, Some(element) if element.name == "Press" && element.enabled));
    let field = elements.iter().find(|element| element.role == "test.field");
    assert!(matches!(field, Some(element) if element.name == "[redacted]" && element.sensitive));
    Ok(())
}
