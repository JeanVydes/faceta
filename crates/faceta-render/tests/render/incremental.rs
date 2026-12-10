//! Incremental composition: damage across skipped revisions and cache bounds.

use faceta::{core::identity::NodeId, layout::Bounds};
use faceta_core::identity::RuntimeId;
use faceta_render::{Cache, Painted, compose, compose_with_origin, full};
use faceta_style::{Color, Insets, Length, Size};

fn node(slot: usize) -> NodeId {
    NodeId::for_test(RuntimeId::for_test(1), slot, 0)
}

fn painted(slot: usize, x: f32, color: Color) -> Painted {
    Painted {
        node: node(slot),
        bounds: Bounds {
            x,
            y: 0.0,
            size: Size::new(Length::units(10), Length::units(10)),
        },
        background: Some(color),
        border: None,
        radius: Insets::default(),
        opacity: 1.0,
        shadows: Vec::new(),
        gradient: None,
        clips: false,
    }
}

#[test]
fn unchanged_revision_produces_no_damage() {
    let first = full(vec![painted(1, 0.0, Color::BLACK)]);
    let frame = compose(&first, &[painted(1, 0.0, Color::BLACK)]);
    assert!(frame.damage.is_empty());
    assert_eq!(frame.work.invalidated, 0);
    assert_eq!(frame.work.reused, 1);
}

#[test]
fn skipped_revisions_cover_displayed_and_final_bounds() {
    // Revision 1 is displayed; 2 and 3 are never presented; 4 is applied.
    let displayed = full(vec![painted(1, 0.0, Color::BLACK)]);
    let applied_two = compose(&displayed, &[painted(1, 5.0, Color::rgb(255, 0, 0))]);
    let applied_three = compose(&applied_two, &[painted(1, 9.0, Color::rgb(0, 255, 0))]);
    let final_frame = compose_with_origin(
        &applied_three,
        &displayed.painted,
        &[painted(1, 12.0, Color::rgb(0, 0, 255))],
    );
    // The presenter still shows revision 1, so damage spans 0..=12.
    assert!(final_frame.damage.iter().any(|region| region.x == 0.0));
    assert!(final_frame.damage.iter().any(|region| region.x == 12.0));
}

#[test]
fn removal_damages_the_old_bounds() {
    let applied = full(vec![
        painted(1, 0.0, Color::BLACK),
        painted(2, 20.0, Color::BLACK),
    ]);
    let frame = compose(&applied, &[painted(1, 0.0, Color::BLACK)]);
    assert!(frame.damage.iter().any(|region| region.x == 20.0));
}

#[test]
fn cache_is_bounded_and_evicts_least_recently_used() {
    let mut cache: Cache<u32, &'static str> = Cache::new(2);
    cache.insert(1, "one");
    cache.insert(2, "two");
    assert_eq!(cache.get(&1), Some(&"one"));
    cache.insert(3, "three");
    assert_eq!(cache.get(&2), None, "the least recently used entry is gone");
    assert_eq!(cache.get(&1), Some(&"one"));
    let stats = cache.stats();
    assert_eq!(stats.entries, 2);
    assert_eq!(stats.evictions, 1);
    assert_eq!(cache.capacity(), 2);
}

#[test]
fn cache_clear_drops_everything() {
    let mut cache: Cache<u32, u32> = Cache::new(4);
    cache.insert(1, 1);
    cache.miss();
    cache.clear();
    assert_eq!(cache.stats().entries, 0);
    assert_eq!(cache.stats().misses, 1);
    assert_eq!(cache.get(&1), None);
}
