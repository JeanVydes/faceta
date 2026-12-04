//! A terminal projection of a Faceta snapshot.
//!
//! Each visible node becomes a filled cell rectangle with its accessible name
//! written inside. This is a presenter, not a widget library: an application
//! decides what its nodes mean, and the terminal host only draws them.

use super::{Capabilities, Cells, resolve};
use faceta_core::runtime::Snapshot;
use faceta_core::view::{Bounds, LayoutResult};
use faceta_style::Color;

/// Options for one terminal frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameOptions {
    /// Terminal width in cells.
    pub width: u16,
    /// Terminal height in cells.
    pub height: u16,
    /// What the terminal can display.
    pub capabilities: Capabilities,
    /// Fallback background when a node has none.
    pub background: Option<Color>,
}

impl Default for FrameOptions {
    fn default() -> Self {
        Self {
            width: 80,
            height: 24,
            capabilities: Capabilities::detect(),
            background: None,
        }
    }
}

/// Draws a snapshot into a cell grid.
///
/// In a terminal one logical unit is one cell, and every node occupies at
/// least one row so stacked children never overwrite each other. The layout
/// should therefore be solved with a viewport in cells, not in pixels.
pub fn draw(
    snapshot: &Snapshot,
    layout: &LayoutResult<faceta_core::identity::NodeId>,
    options: FrameOptions,
) -> Cells {
    let mut cells = Cells::new(options.width, options.height);
    for node in snapshot.nodes() {
        let Some(bounds) = layout.bounds(node.id()).copied() else {
            continue;
        };
        let (x, y, width, height) = to_cells(bounds);
        let style = node.style();
        let resolved = resolve(
            None,
            style.background.or(options.background),
            false,
            false,
            false,
            options.capabilities,
        );
        if let Some(background) = resolved.background {
            cells.fill(x, y, width, height, background);
        }
        if let Some(semantics) = node.semantics() {
            let text: String = semantics
                .name()
                .chars()
                .take(usize::from(width.saturating_sub(1)))
                .collect();
            cells.write(x.saturating_add(1), y, &text);
        }
    }
    cells
}

fn to_cells(bounds: Bounds) -> (u16, u16, u16, u16) {
    let x = bounds.x.max(0.0).round() as u16;
    let y = bounds.y.max(0.0).round() as u16;
    let width = bounds.size.width.get().ceil().max(1.0) as u16;
    let height = bounds.size.height.get().ceil().max(1.0) as u16;
    (x, y, width, height)
}
