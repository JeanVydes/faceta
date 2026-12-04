//! Pointer and keyboard routing: order, cancellation, and state transitions.

use faceta::{core::input::Pointer, layout::Bounds};
use faceta_core::{
    identity::NodeId,
    identity::RuntimeId,
    input::{InputEvent, Key, Modifiers},
    view::Action,
};
use faceta_desktop::{HitArea, Router};
use faceta_style::{Length, Size};

fn node(slot: usize) -> NodeId {
    NodeId::for_test(RuntimeId::for_test(1), slot, 0)
}

fn bounds(x: f32, y: f32, width: f32, height: f32) -> Bounds {
    Bounds {
        x,
        y,
        size: Size::new(Length::units(width as u16), Length::units(height as u16)),
    }
}

fn areas() -> Vec<HitArea> {
    // A large background with a small button painted on top.
    vec![
        HitArea::new(node(0), bounds(0.0, 0.0, 100.0, 100.0)),
        HitArea::new(node(1), bounds(10.0, 10.0, 20.0, 20.0)),
    ]
}

fn actions(emitted: &[faceta_desktop::Emitted]) -> Vec<Action> {
    emitted.iter().map(|event| event.action).collect()
}

#[test]
fn hover_enters_topmost_and_leaves_on_exit() {
    let mut router = Router::new();
    let inside = router.route(
        &InputEvent::PointerMoved(Pointer { x: 15.0, y: 15.0 }),
        &areas(),
    );
    assert_eq!(actions(&inside), vec![Action::Hover]);
    assert_eq!(router.hovered(), Some(node(1)));

    let outside = router.route(
        &InputEvent::PointerMoved(Pointer { x: 60.0, y: 60.0 }),
        &areas(),
    );
    assert_eq!(actions(&outside), vec![Action::Leave, Action::Hover]);
    assert_eq!(router.hovered(), Some(node(0)));

    let away = router.route(
        &InputEvent::PointerMoved(Pointer { x: 300.0, y: 300.0 }),
        &areas(),
    );
    assert_eq!(actions(&away), vec![Action::Leave]);
    assert_eq!(router.hovered(), None);
}

#[test]
fn press_and_release_over_the_same_node_activate() {
    let mut router = Router::new();
    let point = Pointer { x: 15.0, y: 15.0 };
    assert_eq!(
        actions(&router.route(&InputEvent::PointerPressed(point), &areas())),
        vec![Action::Press]
    );
    assert_eq!(router.pressed(), Some(node(1)));
    assert_eq!(
        actions(&router.route(&InputEvent::PointerReleased(point), &areas())),
        vec![Action::Release, Action::Activate]
    );
    assert_eq!(router.pressed(), None);
}

#[test]
fn release_outside_the_pressed_node_does_not_activate() {
    let mut router = Router::new();
    router.route(
        &InputEvent::PointerPressed(Pointer { x: 15.0, y: 15.0 }),
        &areas(),
    );
    let emitted = router.route(
        &InputEvent::PointerReleased(Pointer { x: 80.0, y: 80.0 }),
        &areas(),
    );
    assert_eq!(actions(&emitted), vec![Action::Release]);
}

#[test]
fn pressing_another_node_cancels_the_previous_press() {
    let mut router = Router::new();
    router.route(
        &InputEvent::PointerPressed(Pointer { x: 15.0, y: 15.0 }),
        &areas(),
    );
    let emitted = router.route(
        &InputEvent::PointerPressed(Pointer { x: 80.0, y: 80.0 }),
        &areas(),
    );
    assert_eq!(
        emitted
            .iter()
            .map(|event| (event.target, event.action))
            .collect::<Vec<_>>(),
        vec![(node(1), Action::Release), (node(0), Action::Press)]
    );
}

#[test]
fn focus_emits_blur_then_focus_and_skips_repeats() {
    let mut router = Router::new();
    assert_eq!(actions(&router.focus(Some(node(1)))), vec![Action::Focus]);
    assert!(router.focus(Some(node(1))).is_empty());
    assert_eq!(
        actions(&router.focus(Some(node(0)))),
        vec![Action::Blur, Action::Focus]
    );
    assert_eq!(actions(&router.focus(None)), vec![Action::Blur]);
}

#[test]
fn keys_act_on_the_focused_node() {
    let mut router = Router::new();
    let enter = InputEvent::KeyPressed {
        key: Key::Enter,
        modifiers: Modifiers::default(),
    };
    assert!(router.route(&enter, &[]).is_empty(), "no focus, no action");

    router.focus(Some(node(1)));
    let emitted = router.route(&enter, &[]);
    assert_eq!(
        emitted.first().map(|event| (event.target, event.action)),
        Some((node(1), Action::Activate))
    );

    let typed = InputEvent::KeyPressed {
        key: Key::Character('ñ'),
        modifiers: Modifiers::default(),
    };
    let emitted = router.route(&typed, &[]);
    assert_eq!(
        emitted.first().map(|event| event.action),
        Some(Action::Change)
    );
    assert_eq!(
        emitted.first().map(|event| event.payload.clone()),
        Some(faceta_core::runtime::Payload::Text("ñ".to_owned()))
    );
}

#[test]
fn window_blur_releases_press_and_hover_but_keeps_focus() {
    let mut router = Router::new();
    router.focus(Some(node(1)));
    router.route(
        &InputEvent::PointerMoved(Pointer { x: 15.0, y: 15.0 }),
        &areas(),
    );
    router.route(
        &InputEvent::PointerPressed(Pointer { x: 15.0, y: 15.0 }),
        &areas(),
    );
    let emitted = router.route(&InputEvent::FocusChanged(false), &areas());
    assert_eq!(actions(&emitted), vec![Action::Release, Action::Leave]);
    assert_eq!(router.focused(), Some(node(1)));
    assert_eq!(router.pressed(), None);
    assert_eq!(router.hovered(), None);
}

#[test]
fn an_emission_becomes_a_revision_guarded_request() {
    let router = Router::new();
    let _ = router;
    let emitted = faceta_desktop::Emitted {
        target: node(1),
        action: Action::Activate,
        payload: faceta_core::runtime::Payload::None,
    };
    let revision = faceta_core::runtime::Revision::for_test(RuntimeId::for_test(1), 3);
    let request = emitted.request(revision);
    assert_eq!(request.expected_revision(), Some(revision));
    assert_eq!(request.action(), Action::Activate);
    assert_eq!(request.target(), node(1));
}
