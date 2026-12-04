//! Reference layout for a published projection.
//!
//! This bridges the portable model to the solver: it turns each retained node
//! into a layout item, measures leaves through the text shaper, and returns a
//! resolved box per node handle. It is a reference implementation: correct and
//! deterministic first, incremental later.

use faceta_core::{identity::NodeId, runtime::Snapshot, view::NodeSnapshot};
use faceta_layout::{Bounds, LayoutError, LayoutItem, LayoutResult, Length, Measure, Size, solve};
use faceta_style::TextStyle;

use super::text::{TextError, shape};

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
    solve(items, viewport, |id, measure| {
        let node = lookup.get(&id).ok_or(MeasureError::MissingNode)?;
        measure_node(node, measure)
    })
}

/// Measures one leaf from its accessible name and declared layout.
fn measure_node(node: &NodeSnapshot, measure: Measure) -> Result<Size<Length>, MeasureError> {
    let text = node.semantics().map_or("", |semantics| semantics.name());
    // Measure with the typography the node declares, so wrapped text and the
    // solved box agree.
    let style = node
        .style()
        .text
        .unwrap_or_else(|| TextStyle::new().size(Length::units(14)));
    let available = match measure.available.width {
        faceta_layout::Available::Definite(width) => width,
        faceta_layout::Available::MinContent | faceta_layout::Available::MaxContent => 10_000.0,
    };
    let width = Length::new(available).unwrap_or(Length::ZERO);
    let shaped = shape(text, &style, width)?;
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
