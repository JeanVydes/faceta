//! Reference layout for a published projection.
//!
//! This bridges the portable model to the solver: it turns each retained node
//! into a layout item, measures leaves through the text shaper, and returns a
//! resolved box per node handle. It is a reference implementation: correct and
//! deterministic first, incremental later.

use faceta_core::{identity::NodeId, runtime::Snapshot, view::NodeSnapshot};
use faceta_layout::{Bounds, LayoutError, LayoutItem, LayoutResult, Length, Measure, Size, solve};
use faceta_style::TextStyle;

use super::text::{TextError, shape_rich};

/// A node could not be measured.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum MeasureError {
    /// Text shaping failed for a leaf.
    #[error(transparent)]
    Text(#[from] TextError),
    /// A layout item referred to a node that is not in the snapshot.
    #[error("layout referred to an unknown node")]
    MissingNode,
}

/// Solves the layout of every node in a snapshot.
///
/// The viewport is supplied by the presenter in logical units. Nodes are laid
/// out in snapshot order, which is parent-before-child.
///
/// # Errors
///
/// Returns a layout error for an inconsistent tree or a failed measurement.
pub fn layout(
    snapshot: &Snapshot,
    viewport: Size<Length>,
) -> Result<LayoutResult<NodeId>, LayoutError<MeasureError>> {
    let nodes = snapshot.nodes();
    let items = nodes.iter().map(|node| LayoutItem {
        id: node.id(),
        parent: node.parent(),
        style: node.layout(),
    });
    let lookup: std::collections::HashMap<NodeId, &NodeSnapshot> =
        nodes.iter().map(|node| (node.id(), node)).collect();
    let solved = solve(items, viewport, |id, measure| {
        let node = lookup.get(&id).ok_or(MeasureError::MissingNode)?;
        measure_node(node, measure)
    })?;
    Ok(apply_scroll(nodes, &solved))
}

/// Shifts the descendants of each scrolling box and clips them to it.
///
/// The solver has no notion of scroll, so this runs after it: a child of a
/// scrolled container is translated by the negated offset and its box is
/// intersected with the container's padding box.
fn apply_scroll(nodes: &[NodeSnapshot], solved: &LayoutResult<NodeId>) -> LayoutResult<NodeId> {
    use std::collections::HashMap;

    let by_id: HashMap<NodeId, &NodeSnapshot> =
        nodes.iter().map(|node| (node.id(), node)).collect();
    let mut boxes: HashMap<NodeId, Bounds> =
        solved.iter().map(|(id, bounds)| (*id, *bounds)).collect();

    for node in nodes {
        let offset = node.layout().scroll;
        if offset.width == 0.0 && offset.height == 0.0 {
            continue;
        }
        let Some(container) = boxes.get(&node.id()).copied() else {
            continue;
        };
        let clip = shrink(container, node.layout().padding);
        for descendant in nodes {
            if !descends_from(descendant.parent(), node.id(), &by_id) {
                continue;
            }
            if let Some(bounds) = boxes.get_mut(&descendant.id()) {
                bounds.x -= offset.width;
                bounds.y -= offset.height;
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
fn descends_from(
    mut node: Option<NodeId>,
    ancestor: NodeId,
    by_id: &std::collections::HashMap<NodeId, &NodeSnapshot>,
) -> bool {
    while let Some(current) = node {
        if current == ancestor {
            return true;
        }
        node = by_id.get(&current).and_then(|entry| entry.parent());
    }
    false
}

/// Shrinks a box by its padding on each side.
fn shrink(bounds: Bounds, padding: faceta_style::Insets<Length>) -> Bounds {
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

/// Measures one leaf from its content and declared layout.
///
/// The returned size is the content box: the solver adds the node's padding
/// itself, and `measure.available` is already reduced by it. Measuring at that
/// width is what keeps a line from wrapping differently than it paints.
fn measure_node(node: &NodeSnapshot, measure: Measure) -> Result<Size<Length>, MeasureError> {
    // Measure the same value the presenter draws: rich text with its per-span
    // styles when present, the accessible name in the node's style otherwise.
    let fallback = node
        .style()
        .text
        .unwrap_or_else(|| TextStyle::new().size(Length::units(14)));
    let spans: Vec<(String, TextStyle)> = match node.content() {
        Some(rich) => rich
            .spans()
            .iter()
            .map(|span| (span.text().to_owned(), *span.style()))
            .collect(),
        None => node
            .semantics()
            .map(|semantics| (semantics.name().to_owned(), fallback))
            .into_iter()
            .collect(),
    };
    let available = match measure.available.width {
        faceta_layout::Available::Definite(width) => width.max(1.0),
        faceta_layout::Available::MinContent | faceta_layout::Available::MaxContent => 10_000.0,
    };
    let width = Length::new(available).unwrap_or(Length::ZERO);
    let shaped = shape_rich(&spans, width)?;
    let (text_width, text_height) = shaped.size();
    Ok(Size::new(
        measure
            .known
            .width
            .and_then(|value| Length::new(value).ok())
            .unwrap_or_else(|| Length::new(text_width).unwrap_or(Length::ZERO)),
        measure
            .known
            .height
            .and_then(|value| Length::new(value).ok())
            .unwrap_or_else(|| Length::new(text_height).unwrap_or(Length::ZERO)),
    ))
}

/// Returns the viewport-relative origin of a node, or `None` if it has none.
pub fn origin(result: &LayoutResult<NodeId>, node: NodeId) -> Option<(f32, f32)> {
    result
        .bounds(node)
        .map(|bounds: &Bounds| (bounds.x, bounds.y))
}
