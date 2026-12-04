//! Clip-aware hit testing over resolved geometry.
//!
//! Hit testing is pure geometry. It knows nothing about nodes or widgets: a
//! caller supplies the box of each region, the clip that applies to it, and
//! the point, and receives which region was hit.

use faceta_style::{Length, Size};

use super::Bounds;

/// A resolved box used for spatial queries.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Region {
    /// Key the caller uses to identify the region.
    pub id: u64,
    /// Border box in viewport coordinates.
    pub bounds: Bounds,
    /// Visible area, which may be smaller than the bounds.
    pub clip: Bounds,
    /// Paint order; a larger value is on top.
    pub depth: u32,
}

impl Region {
    /// Creates a region whose clip equals its bounds.
    pub fn new(id: u64, bounds: Bounds, depth: u32) -> Self {
        Self {
            id,
            bounds,
            clip: bounds,
            depth,
        }
    }

    /// Restricts the region to the intersection with an ancestor clip.
    pub fn clipped(mut self, clip: Bounds) -> Self {
        self.clip = intersect(self.clip, clip).unwrap_or(EMPTY);
        self
    }

    /// Reports whether the point is inside both the bounds and the clip.
    pub fn contains(&self, point: Point) -> bool {
        contains(self.bounds, point) && contains(self.clip, point)
    }
}

/// An empty box at the origin.
pub const EMPTY: Bounds = Bounds {
    x: 0.0,
    y: 0.0,
    size: Size {
        width: Length::ZERO,
        height: Length::ZERO,
    },
};

/// A logical point in viewport coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    /// Horizontal position.
    pub x: f32,
    /// Vertical position.
    pub y: f32,
}

/// The region under a point, or `None` when the point is clipped away.
///
/// The topmost region wins, so paint order decides overlap.
pub fn hit(regions: &[Region], point: Point) -> Option<&Region> {
    regions
        .iter()
        .filter(|region| region.contains(point))
        .max_by_key(|region| region.depth)
}

fn contains(bounds: Bounds, point: Point) -> bool {
    point.x >= bounds.x
        && point.y >= bounds.y
        && point.x < bounds.x + bounds.size.width.get()
        && point.y < bounds.y + bounds.size.height.get()
}

fn intersect(a: Bounds, b: Bounds) -> Option<Bounds> {
    let x = a.x.max(b.x);
    let y = a.y.max(b.y);
    let right = (a.x + a.size.width.get()).min(b.x + b.size.width.get());
    let bottom = (a.y + a.size.height.get()).min(b.y + b.size.height.get());
    if right <= x || bottom <= y {
        return None;
    }
    Some(Bounds {
        x,
        y,
        size: Size::new(Length::new(right - x).ok()?, Length::new(bottom - y).ok()?),
    })
}
