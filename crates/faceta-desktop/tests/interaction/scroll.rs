//! Momentum, thumb geometry, and edge behavior of scroll containers.

use faceta::core::view::ScrollCommand;
use faceta_desktop::ScrollBar;

#[test]
fn a_fling_decays_and_stops() {
    let mut bar = ScrollBar::new(1000.0, 100.0);
    bar.fling(500.0);
    let mut last = bar.offset();
    for _ in 0..200 {
        let next = bar.advance(1.0 / 60.0);
        assert!(next >= last, "momentum never moves backwards");
        last = next;
    }
    assert!(!bar.is_moving(), "the fling must settle");
    assert!(bar.offset() <= 900.0, "clamped to the content bounds");
}

#[test]
fn a_fling_stops_at_the_edge() {
    let mut bar = ScrollBar::new(200.0, 100.0);
    bar.fling(10_000.0);
    for _ in 0..50 {
        bar.advance(1.0 / 60.0);
    }
    assert_eq!(bar.offset(), 100.0);
    assert!(!bar.is_moving());
}

#[test]
fn zero_friction_stops_momentum() {
    let mut bar = ScrollBar::new(1000.0, 100.0).with_friction(0.0);
    bar.fling(500.0);
    bar.advance(1.0 / 60.0);
    assert!(!bar.is_moving());
}

#[test]
fn a_direct_command_cancels_momentum() {
    let mut bar = ScrollBar::new(1000.0, 100.0);
    bar.fling(500.0);
    let offset = bar.apply(ScrollCommand::To(0.0));
    assert_eq!(offset, 0.0);
    assert!(!bar.is_moving());
}

#[test]
fn the_thumb_is_proportional_and_grabbable() {
    let bar = ScrollBar::new(1000.0, 100.0);
    let (start, length) = bar.thumb();
    assert_eq!(start, 0.0);
    assert!((8.0..=100.0).contains(&length));

    let short = ScrollBar::new(10.0, 100.0);
    assert_eq!(short.thumb(), (0.0, 100.0), "no scrollbar when it all fits");
}

#[test]
fn dragging_the_thumb_moves_the_content() {
    let mut bar = ScrollBar::new(1000.0, 100.0);
    let (_, length) = bar.thumb();
    let travel = 100.0 - length;
    let offset = bar.drag_thumb(travel);
    assert!((offset - 900.0).abs() < 0.001, "{offset}");
    assert_eq!(bar.drag_thumb(0.0), 0.0);
}

#[test]
fn shrinking_content_reclamps_the_offset() {
    let mut bar = ScrollBar::new(1000.0, 100.0);
    bar.apply(ScrollCommand::To(900.0));
    bar.set_content(150.0);
    assert!(bar.offset() <= 50.0);
}
