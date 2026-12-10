//! Retained paint fragments and cost-bounded caches.

use faceta::{core::identity::NodeId, layout::Bounds};
use faceta_core::identity::RuntimeId;
use faceta_render::{Cache, Painted, retain};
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
fn unchanged_boxes_retain_their_fragments() {
    let first = retain(
        &[],
        &[
            painted(1, 0.0, Color::BLACK),
            painted(2, 20.0, Color::BLACK),
        ],
    );
    assert_eq!(first.work.recorded, 2);
    let second = retain(
        &first.retained,
        &[
            painted(1, 0.0, Color::BLACK),
            painted(2, 20.0, Color::BLACK),
        ],
    );
    assert_eq!(
        second.work,
        faceta_render::FragmentWork {
            visited: 2,
            retained: 2,
            recorded: 0,
            removed: 0,
        }
    );
}

#[test]
fn a_changed_property_records_only_that_fragment() {
    let first = retain(
        &[],
        &[
            painted(1, 0.0, Color::BLACK),
            painted(2, 20.0, Color::BLACK),
        ],
    );
    let second = retain(
        &first.retained,
        &[
            painted(1, 0.0, Color::BLACK),
            painted(2, 20.0, Color::rgb(255, 0, 0)),
        ],
    );
    assert_eq!(second.work.retained, 1);
    assert_eq!(second.work.recorded, 1);
}

#[test]
fn removed_boxes_release_their_fragments() {
    let first = retain(
        &[],
        &[
            painted(1, 0.0, Color::BLACK),
            painted(2, 20.0, Color::BLACK),
        ],
    );
    let second = retain(&first.retained, &[painted(1, 0.0, Color::BLACK)]);
    assert_eq!(second.work.removed, 1);
    assert_eq!(second.retained.len(), 1);
}

#[test]
fn a_new_resource_generation_invalidates_the_key() {
    let box_ = painted(1, 0.0, Color::BLACK);
    let before = faceta_render::FragmentKey::new(&box_);
    let after = faceta_render::FragmentKey::new(&box_).with_generation(7);
    assert_ne!(before, after, "a replaced resource cannot reuse commands");
}

#[test]
fn the_cache_is_bounded_by_cost_not_only_entries() {
    // Room for many entries, but only 100 units of cost.
    let mut cache: Cache<u32, &'static str> = Cache::with_budget(16, 100);
    cache.insert_with(1, "small", 10);
    cache.insert_with(2, "large", 80);
    assert_eq!(cache.cost(), 90);
    // A third entry cannot fit without evicting the least recently used.
    cache.insert_with(3, "medium", 30);
    assert!(cache.cost() <= 100);
    assert!(cache.stats().evictions >= 1, "cost pressure evicts entries");
    assert_eq!(cache.get(&3), Some(&"medium"));
    assert_eq!(cache.get(&1), None, "the oldest entry made room");
}

#[test]
fn an_entry_larger_than_the_budget_is_not_retained() {
    let mut cache: Cache<u32, &'static str> = Cache::with_budget(4, 10);
    cache.insert_with(1, "huge", 11);
    assert_eq!(cache.get(&1), None);
    assert_eq!(cache.cost(), 0);
    assert_eq!(cache.stats().entries, 0);
}
