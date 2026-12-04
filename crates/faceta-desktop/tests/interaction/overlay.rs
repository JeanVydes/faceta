//! Overlay policy: modal trapping, outside dismissal, and focus restoration.

use faceta_core::{
    identity::{NodeId, RuntimeId},
    interaction::Focus,
};
use faceta_desktop::{Overlay, OverlayKind, Overlays, PressOutcome};

fn node(slot: usize) -> NodeId {
    NodeId::for_test(RuntimeId::for_test(1), slot, 0)
}

#[test]
fn a_modal_traps_focus_and_restores_it() {
    let mut focus = Focus::new();
    let base = node(0);
    let dialog = node(1);
    let inside = node(2);
    focus.admit_root(base);
    focus.focus(base).ok();

    let mut overlays = Overlays::new();
    overlays.open(Overlay::modal(dialog), &mut focus, [dialog, inside]);
    assert!(overlays.is_modal());
    assert_eq!(focus.focused(), Some(dialog));
    assert!(focus.focus(base).is_err(), "focus cannot leave the modal");

    let closed = overlays.close(&mut focus);
    assert_eq!(closed.map(|overlay| overlay.node), Some(dialog));
    assert_eq!(focus.focused(), Some(base), "previous focus is restored");
}

#[test]
fn a_modal_blocks_outside_presses() {
    let mut focus = Focus::new();
    let dialog = node(1);
    let mut overlays = Overlays::new();
    overlays.open(Overlay::modal(dialog), &mut focus, [dialog]);
    assert_eq!(
        overlays.press(Some(node(9)), &mut focus),
        PressOutcome::Blocked(dialog)
    );
    assert_eq!(overlays.len(), 1, "a modal stays open");
    assert_eq!(
        overlays.press(Some(dialog), &mut focus),
        PressOutcome::Inside
    );
}

#[test]
fn a_popover_dismisses_on_an_outside_press() {
    let mut focus = Focus::new();
    let base = node(0);
    let popover = node(1);
    focus.admit_root(base);
    focus.focus(base).ok();
    let mut overlays = Overlays::new();
    overlays.open(Overlay::popover(popover), &mut focus, [popover]);
    assert_eq!(
        overlays.press(Some(popover), &mut focus),
        PressOutcome::Inside
    );
    assert_eq!(
        overlays.press(Some(base), &mut focus),
        PressOutcome::Dismissed(popover)
    );
    assert!(overlays.is_empty());
}

#[test]
fn a_menu_closes_after_its_selection() {
    let mut focus = Focus::new();
    let menu = node(1);
    let item = node(2);
    let mut overlays = Overlays::new();
    overlays.open(Overlay::menu(menu), &mut focus, [menu, item]);
    assert_eq!(overlays.press(Some(item), &mut focus), PressOutcome::Inside);
    assert_eq!(
        overlays.top().map(|overlay| overlay.kind),
        Some(OverlayKind::Menu)
    );
    assert!(overlays.close(&mut focus).is_some());
    assert!(overlays.is_empty());
}

#[test]
fn a_tooltip_never_takes_focus() {
    let mut focus = Focus::new();
    let base = node(0);
    focus.admit_root(base);
    focus.focus(base).ok();
    let mut overlays = Overlays::new();
    overlays.open(
        Overlay {
            node: node(3),
            kind: OverlayKind::Tooltip,
            dismiss_on_outside: false,
        },
        &mut focus,
        [],
    );
    assert_eq!(focus.focused(), Some(base));
    assert!(!overlays.is_modal());
}

#[test]
fn nested_overlays_close_innermost_first() {
    let mut focus = Focus::new();
    let first = node(1);
    let second = node(2);
    let mut overlays = Overlays::new();
    overlays.open(Overlay::popover(first), &mut focus, [first]);
    overlays.open(Overlay::modal(second), &mut focus, [second]);
    assert_eq!(overlays.len(), 2);
    assert_eq!(
        overlays.close(&mut focus).map(|overlay| overlay.node),
        Some(second)
    );
    assert_eq!(
        overlays.close(&mut focus).map(|overlay| overlay.node),
        Some(first)
    );
    assert!(overlays.close(&mut focus).is_none());
}

#[test]
fn no_overlay_means_normal_routing() {
    let mut focus = Focus::new();
    let mut overlays = Overlays::new();
    assert_eq!(
        overlays.press(Some(node(0)), &mut focus),
        PressOutcome::NoOverlay
    );
    assert!(overlays.top().is_none());
}
