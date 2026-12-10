//! Scroll translation and clipping as a shared post-solve step.
//!
//! The solver has no notion of scroll: a scrolling container lays out its
//! content as if the offset were zero. This step applies the offset afterwards:
//! every descendant of a scrolling box is translated by the negated offset and
//! clipped to the box's padding box, so content cannot paint outside it.

use std::collections::HashMap;

use faceta_style::Insets;

use crate::{Bounds, LayoutResult, Length, Size};

/// The scroll and clip intent of one node, in projection order.
///
/// Parents must precede their children, which every projection already
/// guarantees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollNode<K> {
    /// Identity of the node in the solved result.
    pub id: K,
    /// Parent identity, or `None` for a root.
    pub parent: Option<K>,
    /// Offset applied to this node's descendants, in logical units.
    ///
    /// Positive values move the content up and left, as a wheel scroll does.
    pub offset: Size<f32>,
    /// Padding between the box edge and the area content is clipped to.
    pub padding: Insets<Length>,
    /// Whether descendants are clipped to the padding box.
    ///
    /// A node with a non-zero offset is always clipped: an offset without a
    /// clip would move content outside its container.
    pub clips: bool,
}

impl<K> ScrollNode<K> {
    /// Creates a descriptor for a node that neither scrolls nor clips.
    pub fn new(id: K, parent: Option<K>) -> Self {
        Self {
            id,
            parent,
            offset: Size::new(0.0, 0.0),
            padding: Insets::default(),
            clips: false,
        }
    }

    /// Sets the scroll offset applied to descendants.
    pub fn scrolled(mut self, offset: Size<f32>) -> Self {
        self.offset = offset;
        self
    }

    /// Sets the padding the clip area is inset by.
    pub fn padded(mut self, padding: Insets<Length>) -> Self {
        self.padding = padding;
        self
    }

    /// Sets whether descendants are clipped to the padding box.
    ///
    /// A non-zero offset clips regardless, because an unclipped offset would
    /// move content outside its container.
    pub fn clipped(mut self, clips: bool) -> Self {
        self.clips = clips;
        self
    }

    /// Clips descendants to this node's padding box.
    pub fn clipping(mut self) -> Self {
        self.clips = true;
        self
    }
    /// Reports whether this node shifts or clips its descendants.
    fn affects_children(&self) -> bool {
        self.clips || self.offset.width != 0.0 || self.offset.height != 0.0
    }
}

/// Shifts the descendants of each scrolling box and clips them to it.
///
/// Nodes outside every scrolling box keep their solved box. A descendant of
/// several nested scrolling boxes accumulates each offset and is clipped by
/// each of them, which is equivalent to the innermost clip because an inner
/// clip already lies inside the outer one. A box fully scrolled out of view
/// collapses to a zero-sized box at the clip origin instead of disappearing, so
/// its identity survives.
pub fn apply_scroll<K: Copy + Eq + std::hash::Hash>(
    solved: &LayoutResult<K>,
    nodes: &[ScrollNode<K>],
) -> LayoutResult<K> {
    let by_id: HashMap<K, &ScrollNode<K>> = nodes.iter().map(|node| (node.id, node)).collect();
    let mut boxes: HashMap<K, Bounds> = solved.iter().map(|(id, bounds)| (*id, *bounds)).collect();

    for node in nodes.iter().filter(|node| node.affects_children()) {
        let Some(container) = boxes.get(&node.id).copied() else {
            continue;
        };
        let clip = shrink(container, node.padding);
        for descendant in nodes {
            if !descends_from(descendant.parent, node.id, &by_id) {
                continue;
            }
            if let Some(bounds) = boxes.get_mut(&descendant.id) {
                bounds.x -= node.offset.width;
                bounds.y -= node.offset.height;
                *bounds = intersect(*bounds, clip).unwrap_or(Bounds {
                    x: clip.x,
                    y: clip.y,
                    size: Size::new(Length::ZERO, Length::ZERO),
                });
            }
        }
    }
    LayoutResult::from_boxes(boxes)
}

/// Reports whether `node` is a strict descendant of `ancestor`.
fn descends_from<K: Copy + Eq + std::hash::Hash>(
    mut node: Option<K>,
    ancestor: K,
    by_id: &HashMap<K, &ScrollNode<K>>,
) -> bool {
    while let Some(current) = node {
        if current == ancestor {
            return true;
        }
        node = by_id.get(&current).and_then(|entry| entry.parent);
    }
    false
}

/// Shrinks a box by its padding on each side.
fn shrink(bounds: Bounds, padding: Insets<Length>) -> Bounds {
    let horizontal = padding.left.get() + padding.right.get();
    let vertical = padding.top.get() + padding.bottom.get();
    Bounds {
        x: bounds.x + padding.left.get(),
        y: bounds.y + padding.top.get(),
        size: Size::new(
            Length::new((bounds.size.width.get() - horizontal).max(0.0)).unwrap_or(Length::ZERO),
            Length::new((bounds.size.height.get() - vertical).max(0.0)).unwrap_or(Length::ZERO),
        ),
    }
}

/// Returns the overlapping box, or `None` when the boxes are disjoint.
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
