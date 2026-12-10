//! Reference layout for a published projection.
//!
//! This bridges the portable model to the solver: it turns each retained node
//! into a layout item, measures leaves through the text shaper, and returns a
//! resolved box per node handle. It is the reference path: correct and
//! deterministic first. [`LayoutCache`](super::LayoutCache) retains the solver
//! tree and must agree with it box for box.

use std::collections::HashMap;

use faceta_core::{identity::NodeId, runtime::Snapshot, view::NodeSnapshot};
use faceta_layout::{
    LayoutError, LayoutItem, LayoutResult, Length, Measure, ScrollNode, Size, apply_scroll, solve,
};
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
    let lookup: HashMap<NodeId, &NodeSnapshot> =
        nodes.iter().map(|node| (node.id(), node)).collect();
    let solved = solve(items, viewport, |id, measure| {
        let node = lookup.get(&id).ok_or(MeasureError::MissingNode)?;
        measure_node(node, measure)
    })?;
    Ok(scroll(nodes, &solved))
}

/// Applies each node's scroll offset and clips to its container.
///
/// The solver has no notion of scroll, so this runs after it on the shared
/// post-solve step in `faceta-layout`.
pub fn scroll(nodes: &[NodeSnapshot], solved: &LayoutResult<NodeId>) -> LayoutResult<NodeId> {
    let descriptors: Vec<ScrollNode<NodeId>> = nodes
        .iter()
        .map(|node| {
            let layout = node.layout();
            ScrollNode::new(node.id(), node.parent())
                .scrolled(layout.scroll)
                .padded(layout.padding)
                .clipped(layout.clips)
        })
        .collect();
    apply_scroll(solved, &descriptors)
}

/// Measures one leaf from its content and declared layout.
///
/// The returned size is the content box: the solver adds the node's padding
/// itself, and `measure.available` is already reduced by it. Measuring at that
/// width is what keeps a line from wrapping differently than it paints.
pub(crate) fn measure_node(
    node: &NodeSnapshot,
    measure: Measure,
) -> Result<Size<Length>, MeasureError> {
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
        .map(|bounds: &faceta_layout::Bounds| (bounds.x, bounds.y))
}
