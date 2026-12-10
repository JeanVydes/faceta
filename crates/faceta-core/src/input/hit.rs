//! Resolved hit areas and pointer lookup shared by every presenter.
//!
//! A presenter solves layout once and builds these areas from the projection.
//! Later entries are on top, matching paint order, so pointer lookup and
//! routing agree with what the user sees.

use faceta_layout::{Bounds, LayoutResult, Length};

use crate::{identity::NodeId, input::Pointer, runtime::Snapshot};

/// A node's resolved box, used for pointer hit testing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HitArea {
    /// Retained node.
    pub node: NodeId,
    /// Resolved box in logical units.
    pub bounds: Bounds,
}

impl HitArea {
    /// Creates a hit area.
    pub fn new(node: NodeId, bounds: Bounds) -> Self {
        Self { node, bounds }
    }

    /// Reports whether the pointer is inside the box.
    pub fn contains(&self, pointer: Pointer) -> bool {
        pointer.x >= self.bounds.x
            && pointer.y >= self.bounds.y
            && pointer.x < self.bounds.x + self.bounds.size.width.get()
            && pointer.y < self.bounds.y + self.bounds.size.height.get()
    }
}

/// Returns the topmost hit area under a pointer.
///
/// Later entries are considered on top, matching paint order.
pub fn topmost(areas: &[HitArea], pointer: Pointer) -> Option<NodeId> {
    areas
        .iter()
        .rev()
        .find(|area| area.contains(pointer))
        .map(|area| area.node)
}

/// Builds hit areas from the actionable nodes of a projection.
///
/// Only nodes that bound an action can receive pointer input, and a zero-area
/// box cannot contain a point, so both are filtered out here instead of in
/// every presenter.
pub fn hit_areas(snapshot: &Snapshot, solved: &LayoutResult<NodeId>) -> Vec<HitArea> {
    snapshot
        .nodes()
        .iter()
        .filter_map(|node| {
            let bounds = solved.bounds(node.id()).copied()?;
            let interactive = node
                .semantics()
                .is_some_and(|semantics| !semantics.actions().is_empty());
            (interactive && bounds.size.width.get() > 0.0 && bounds.size.height.get() > 0.0)
                .then_some(HitArea::new(node.id(), bounds))
        })
        .collect()
}

/// Returns the size of a box as a width and height pair.
pub fn extent(bounds: Bounds) -> (Length, Length) {
    (bounds.size.width, bounds.size.height)
}
