//! Hit testing, scroll intent, and virtualized materialization.

use faceta::{
    core::view::{Scroll, ScrollCommand, VirtualList},
    layout::{Bounds, EMPTY, Length, Point, Region, Size, hit},
};

fn bounds(x: f32, y: f32, width: f32, height: f32) -> Bounds {
    Bounds {
        x,
        y,
        size: Size::new(
            Length::new(width).unwrap_or(Length::ZERO),
            Length::new(height).unwrap_or(Length::ZERO),
        ),
    }
}

#[test]
fn topmost_region_wins_over_overlap() {
    let regions = [
        Region::new(1, bounds(0.0, 0.0, 100.0, 100.0), 0),
        Region::new(2, bounds(10.0, 10.0, 20.0, 20.0), 1),
    ];
    let found = hit(&regions, Point { x: 15.0, y: 15.0 }).map(|region| region.id);
    assert_eq!(found, Some(2));
    let outside = hit(&regions, Point { x: 50.0, y: 50.0 }).map(|region| region.id);
    assert_eq!(outside, Some(1));
}

#[test]
fn clipped_region_rejects_a_point_outside_its_clip() {
    let region =
        Region::new(1, bounds(0.0, 0.0, 100.0, 100.0), 0).clipped(bounds(0.0, 0.0, 40.0, 40.0));
    assert!(hit(&[region], Point { x: 20.0, y: 20.0 }).is_some());
    let region =
        Region::new(1, bounds(0.0, 0.0, 100.0, 100.0), 0).clipped(bounds(0.0, 0.0, 40.0, 40.0));
    assert!(hit(&[region], Point { x: 80.0, y: 20.0 }).is_none());
    assert_eq!(region.clip, bounds(0.0, 0.0, 40.0, 40.0));
    assert_eq!(EMPTY.size.width, Length::ZERO);
}

#[test]
fn scroll_commands_clamp_to_the_reachable_range() {
    let mut scroll = Scroll::new(100.0, 30.0);
    assert_eq!(scroll.max(), 70.0);
    assert_eq!(scroll.apply(ScrollCommand::By(20.0), 30.0), 20.0);
    assert_eq!(scroll.apply(ScrollCommand::By(500.0), 30.0), 70.0);
    assert_eq!(scroll.apply(ScrollCommand::By(-500.0), 30.0), 0.0);
    assert_eq!(
        scroll.apply(
            ScrollCommand::IntoView {
                start: 60.0,
                end: 80.0
            },
            30.0
        ),
        50.0
    );
    assert_eq!(scroll.apply(ScrollCommand::Home, 30.0), 0.0);
}

#[test]
fn virtual_list_materializes_within_its_budget() {
    let keys: Vec<u32> = (0..100).collect();
    let sizes = vec![10.0; 100];
    let list = VirtualList::new(keys, sizes, 50.0)
        .with_overscan(2)
        .with_budget(8);
    let visible = list.visible();
    assert!(visible.len() <= 8, "budget must bound materialization");
    assert!(visible.contains(&0));
}

#[test]
fn insertion_keeps_the_anchor_stable() {
    let keys: Vec<u32> = (0..50).collect();
    let sizes = vec![10.0; 50];
    let mut list = VirtualList::new(keys, sizes, 40.0)
        .with_overscan(0)
        .with_budget(10);
    list.scroll_to(100.0);
    let before = list.visible();
    list.insert(0, 999, 10.0);
    let after = list.visible();
    assert_eq!(before.len(), after.len());
    // The anchored item stays materialized after inserting above it.
    assert!(list.visible_keys().contains(&10));
}

#[test]
fn size_correction_keeps_the_anchor_stable() {
    let keys: Vec<u32> = (0..50).collect();
    let sizes = vec![10.0; 50];
    let mut list = VirtualList::new(keys, sizes, 40.0)
        .with_overscan(0)
        .with_budget(10);
    list.scroll_to(100.0);
    list.resize(0, 100.0);
    assert!(list.visible_keys().contains(&10));
}
