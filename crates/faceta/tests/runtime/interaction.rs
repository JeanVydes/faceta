//! Focus scopes, modal restriction, restoration, and pointer capture.

use faceta::core::{
    identity::NodeId,
    interaction::{CaptureKind, Focus, FocusError},
    runtime::{Application, Limits, Update},
    view::Node,
};
use faceta::headless::Headless;

use super::fixtures::TestResult;

struct Empty;

impl Application for Empty {
    type State = ();
    type Message = ();
    type Effect = ();

    fn view(&self, (): &()) -> Vec<Node<()>> {
        Vec::new()
    }

    fn update(&self, (): &mut (), (): (), _: &mut Update<'_, ()>) {}
}

#[test]
fn modal_scope_restricts_focus_and_restores_it() -> TestResult {
    let host = Headless::new(Empty, (), Limits::default())?;
    let runtime = host.runtime().snapshot().runtime_id();
    let node = |slot: usize, generation: u64| NodeId::for_test(runtime, slot, generation);
    let (a, b, dialog) = (node(0, 0), node(1, 0), node(2, 0));

    let mut focus = Focus::new();
    focus.admit_root(a);
    focus.admit_root(b);
    focus.focus(a)?;

    focus.push_modal(dialog, [dialog]);
    assert!(focus.is_modal());
    // A modal takes focus into its own members and remembers the previous one.
    assert_eq!(focus.focused(), Some(dialog));
    assert_eq!(focus.focus(b), Err(FocusError::OutOfScope(b)));

    assert!(focus.pop_scope());
    assert!(!focus.is_modal());
    assert_eq!(focus.focused(), Some(a));
    Ok(())
}

#[test]
fn capture_is_exclusive_and_released_on_scope_close() -> TestResult {
    let host = Headless::new(Empty, (), Limits::default())?;
    let runtime = host.runtime().snapshot().runtime_id();
    let node = |slot: usize, generation: u64| NodeId::for_test(runtime, slot, generation);
    let (a, b, dialog) = (node(0, 0), node(1, 0), node(2, 0));

    let mut focus = Focus::new();
    focus.admit_root(a);
    focus.admit_root(b);
    focus.begin_capture(a, CaptureKind::Pointer)?;
    assert_eq!(
        focus.begin_capture(b, CaptureKind::Pointer),
        Err(FocusError::AlreadyCaptured(a))
    );
    assert_eq!(focus.release()?.owner(), a);

    focus.begin_capture(b, CaptureKind::Keyboard)?;
    focus.push_modal(dialog, [dialog]);
    assert!(focus.current_capture().is_none());
    assert_eq!(focus.release(), Err(FocusError::NotCaptured));
    Ok(())
}

#[test]
fn tab_order_wraps_and_skips_dead_nodes() -> TestResult {
    let host = Headless::new(Empty, (), Limits::default())?;
    let runtime = host.runtime().snapshot().runtime_id();
    let node = |slot: usize| NodeId::for_test(runtime, slot, 0);
    let (a, b, c) = (node(0), node(1), node(2));

    let mut focus = Focus::new();
    for id in [a, b, c] {
        focus.admit_root(id);
    }
    assert_eq!(focus.next_tab(true), Some(a));
    focus.focus(a)?;
    assert_eq!(focus.next_tab(true), Some(b));
    focus.focus(c)?;
    assert_eq!(focus.next_tab(true), Some(a));
    assert_eq!(focus.next_tab(false), Some(b));

    focus.retain_live(|id| id != b);
    focus.focus(c)?;
    assert_eq!(focus.next_tab(false), Some(a));
    assert_eq!(focus.next_tab(true), Some(a));
    Ok(())
}

#[test]
fn stale_focus_is_dropped_after_reconciliation() -> TestResult {
    let host = Headless::new(Empty, (), Limits::default())?;
    let runtime = host.runtime().snapshot().runtime_id();
    let a = NodeId::for_test(runtime, 0, 0);
    let mut focus = Focus::new();
    focus.admit_root(a);
    focus.focus(a)?;
    focus.retain_live(|_| false);
    assert_eq!(focus.focused(), None);
    Ok(())
}
