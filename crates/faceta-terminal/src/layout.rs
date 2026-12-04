//! Cell-aware layout for terminal presentation.
//!
//! A terminal's logical unit is one character cell, so text is measured as one
//! row per line and one column per character. Solving with these sizes makes
//! every box a sane number of cells instead of a desktop-sized block.

use faceta_core::{identity::NodeId, runtime::Snapshot, view::NodeSnapshot};
use faceta_layout::{
    Available, LayoutError, LayoutItem, LayoutResult, Length, Measure, Size, solve,
};
use unicode_width::UnicodeWidthStr;

/// A node could not be measured.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum MeasureError {
    /// A layout item referred to a node absent from the snapshot.
    #[error("layout referred to an unknown node")]
    MissingNode,
}

/// Solves a projection using terminal cell metrics.
///
/// # Errors
///
/// Returns a layout error for an inconsistent tree or a missing node.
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
        Ok(measure_node(node, measure))
    })
}

/// Measures one node as the cells its text needs.
fn measure_node(node: &NodeSnapshot, measure: Measure) -> Size<Length> {
    let text = node.semantics().map_or("", |semantics| semantics.name());
    let mut widest = 0;
    let mut rows = 1_u16;
    for line in text.split('\n') {
        widest = widest.max(UnicodeWidthStr::width(line));
        rows = rows.saturating_add(1);
    }
    rows = rows.saturating_sub(1).max(1);
    let natural = Size::new(
        Length::units(u16::try_from(widest).unwrap_or(u16::MAX)),
        Length::units(rows),
    );
    let width = measure
        .known
        .width
        .and_then(|value| Length::new(value).ok())
        .unwrap_or_else(|| match measure.available.width {
            // Text does not wrap unless the solver constrains it.
            Available::Definite(available) => {
                Length::new(natural.width.get().min(available)).unwrap_or(natural.width)
            }
            Available::MinContent | Available::MaxContent => natural.width,
        });
    let height = measure
        .known
        .height
        .and_then(|value| Length::new(value).ok())
        .unwrap_or(natural.height);
    Size::new(width, height)
}
