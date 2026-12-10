//! A terminal projection of a Faceta snapshot.
//!
//! Each visible node becomes a cell rectangle with its accessible name written
//! inside. This is a presenter, not a widget library: an application decides
//! what its nodes mean, and the terminal host only draws them.
//!
//! The projection keeps the parts of the visual style a terminal can express:
//! per-side borders drawn with box glyphs, backgrounds inherited from the
//! nearest ancestor that set one, text weight and color, and the scrolled
//! viewport of a clipping container. Rounded corners, shadows, gradients, and
//! images have no cell equivalent and degrade to their nearest flat form.

use std::collections::BTreeMap;

use super::{Capabilities, Cell, Cells, glyph::Glyph, resolve};
use faceta_core::{
    identity::NodeId,
    runtime::Snapshot,
    view::{Bounds, LayoutResult, NodeSnapshot},
};
use faceta_style::{Border, Color, Overflow, TextStyle, Weight};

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
pub fn draw(snapshot: &Snapshot, layout: &LayoutResult<NodeId>, options: FrameOptions) -> Cells {
    let mut cells = Cells::new(options.width, options.height);
    let nodes = snapshot.nodes();
    let by_id: BTreeMap<NodeId, &NodeSnapshot> =
        nodes.iter().map(|node| (node.id(), node)).collect();
    let unicode = options.capabilities.unicode;

    // Backgrounds first, in tree order, so a child paints over its parent.
    for node in nodes {
        let Some(area) = viewport(node, &by_id, layout, options) else {
            continue;
        };
        let style = node.style();
        let inherited = inherited_background(node, &by_id, options.background);
        let resolved = resolve(
            None,
            style.background.or(inherited),
            false,
            false,
            false,
            options.capabilities,
        );
        if let Some(background) = resolved.background {
            cells.fill(area.0, area.1, area.2, area.3, background);
        }
    }

    // Text last, clipped to the visible area of its node.
    for node in nodes {
        let Some(area) = viewport(node, &by_id, layout, options) else {
            continue;
        };
        let Some(semantics) = node.semantics() else {
            continue;
        };
        let padding = node.layout().padding;
        let left = padding.left.get().round() as u16;
        let inner = area
            .2
            .saturating_sub(left + padding.right.get().round() as u16);
        if inner == 0 {
            continue;
        }
        // Rich text carries a style per span, so a paragraph keeps its bold
        // words and inline code in the terminal too.
        let base = node.style().text.unwrap_or_default();
        let segments: Vec<(String, TextStyle)> = match node.content() {
            Some(rich) => rich
                .spans()
                .iter()
                .map(|span| (span.text().to_owned(), *span.style()))
                .collect(),
            None => vec![(semantics.name().to_owned(), base)],
        };

        // A one-cell border is part of the box, so text starts inside it.
        let border = node.style().border.map_or((0, 0), |border| {
            (
                border.width.left.get().round() as u16,
                border.width.top.get().round() as u16,
            )
        });
        let right = area.0.saturating_add(area.2).saturating_sub(border.0);
        let bottom = area.1.saturating_add(area.3).saturating_sub(border.1);
        let start = area.0.saturating_add(left).saturating_add(border.0);
        let row = area.1.saturating_add(border.1);
        if row >= bottom || start >= right {
            continue;
        }
        let mut column = start;
        let mut remaining = usize::from(right.saturating_sub(start));
        for (segment, style) in segments {
            if remaining == 0 {
                break;
            }
            let resolved = resolve(
                style.color,
                None,
                style.weight == Weight::Bold,
                false,
                false,
                options.capabilities,
            );
            let shown: String = segment.chars().take(remaining).collect();
            let width = cells.write(column, row, &shown);
            for cell in column..column.saturating_add(width) {
                if let Some(current) = cells.get(cell, row).cloned() {
                    cells.set(
                        cell,
                        row,
                        Cell {
                            foreground: resolved.foreground,
                            bold: resolved.bold,
                            ..current
                        },
                    );
                }
            }
            column = column.saturating_add(width);
            remaining = remaining.saturating_sub(usize::from(width));
        }
    }
    // Borders next, so a label sits inside its outline.
    for node in nodes {
        let Some(area) = viewport(node, &by_id, layout, options) else {
            continue;
        };
        if let Some(border) = node.style().border {
            draw_border(&mut cells, border, area, options.capabilities, unicode);
        }
    }

    cells
}

/// Returns the nearest ancestor background, stopping at the first that sets one.
fn inherited_background(
    node: &NodeSnapshot,
    by_id: &BTreeMap<NodeId, &NodeSnapshot>,
    fallback: Option<Color>,
) -> Option<Color> {
    let mut current = node.parent();
    while let Some(id) = current {
        let Some(parent) = by_id.get(&id) else {
            break;
        };
        if let Some(background) = parent.style().background {
            return Some(background);
        }
        current = parent.parent();
    }
    fallback
}

/// Returns the visible area of a node, honoring the scroll of clipping ancestors.
///
/// A node inside a scrolling viewport is translated by the offset and cut to the
/// viewport's box, which is what the native presenter does with a clip layer.
fn viewport(
    node: &NodeSnapshot,
    by_id: &BTreeMap<NodeId, &NodeSnapshot>,
    layout: &LayoutResult<NodeId>,
    options: FrameOptions,
) -> Option<(u16, u16, u16, u16)> {
    let bounds = layout.bounds(node.id()).copied()?;
    let (mut x, mut y, width, height) = to_cells(bounds)?;
    let mut clip = (0, 0, options.width, options.height);
    let mut current = Some(node.id());
    // Walk outward, applying each clipping ancestor's scroll and box.
    while let Some(id) = current {
        let Some(entry) = by_id.get(&id) else {
            break;
        };
        let Some(entry_bounds) = layout.bounds(id).copied() else {
            break;
        };
        let Some((entry_x, entry_y, entry_width, entry_height)) = to_cells(entry_bounds) else {
            break;
        };
        let scroll = entry.layout().scroll;
        x = (i64::from(x) - scroll.width.round() as i64).max(0) as u16;
        y = (i64::from(y) - scroll.height.round() as i64).max(0) as u16;
        if entry.style().overflow == Overflow::Hidden || entry.layout().clips {
            clip = intersect(clip, (entry_x, entry_y, entry_width, entry_height));
        }
        current = entry.parent();
    }
    let visible = intersect((x, y, width, height), clip);
    (visible.2 > 0 && visible.3 > 0).then_some(visible)
}

/// Intersects two cell rectangles.
fn intersect(a: (u16, u16, u16, u16), b: (u16, u16, u16, u16)) -> (u16, u16, u16, u16) {
    let (ax, ay, aw, ah) = a;
    let (bx, by, bw, bh) = b;
    let x0 = ax.max(bx);
    let y0 = ay.max(by);
    let x1 = ax.saturating_add(aw).min(bx.saturating_add(bw));
    let y1 = ay.saturating_add(ah).min(by.saturating_add(bh));
    (x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0))
}

/// Draws a border's stroked sides with box glyphs.
fn draw_border(
    cells: &mut Cells,
    border: Border,
    area: (u16, u16, u16, u16),
    capabilities: Capabilities,
    unicode: bool,
) {
    // Clamp to the screen so a box that starts near the edge still closes.
    let (x, y, width, height) = intersect(area, (0, 0, cells.width(), cells.height()));
    if width == 0 || height == 0 {
        return;
    }
    let resolved = resolve(Some(border.color), None, false, false, false, capabilities);
    let paint = |cells: &mut Cells, column: u16, row: u16, glyph: Glyph| {
        if let Some(cell) = cells.get(column, row).cloned() {
            cells.set(
                column,
                row,
                Cell {
                    text: glyph.resolve(unicode).to_owned(),
                    foreground: resolved.foreground,
                    continuation: false,
                    ..cell
                },
            );
        }
    };
    let left = border.width.left.get() > 0.0;
    let right = border.width.right.get() > 0.0;
    let top = border.width.top.get() > 0.0;
    let bottom = border.width.bottom.get() > 0.0;
    let x1 = x.saturating_add(width.saturating_sub(1));
    let y1 = y.saturating_add(height.saturating_sub(1));
    if top {
        for column in x..=x1 {
            paint(cells, column, y, super::glyph::glyphs::HORIZONTAL);
        }
    }
    if bottom && y1 != y {
        for column in x..=x1 {
            paint(cells, column, y1, super::glyph::glyphs::HORIZONTAL);
        }
    }
    if left {
        for row in y..=y1 {
            paint(cells, x, row, super::glyph::glyphs::VERTICAL);
        }
    }
    if right && x1 != x {
        for row in y..=y1 {
            paint(cells, x1, row, super::glyph::glyphs::VERTICAL);
        }
    }
    if top && left {
        paint(cells, x, y, super::glyph::glyphs::TOP_LEFT);
    }
    if top && right {
        paint(cells, x1, y, super::glyph::glyphs::TOP_RIGHT);
    }
    if bottom && left && y1 != y {
        paint(cells, x, y1, super::glyph::glyphs::BOTTOM_LEFT);
    }
    if bottom && right && y1 != y {
        paint(cells, x1, y1, super::glyph::glyphs::BOTTOM_RIGHT);
    }
}

/// Converts logical bounds to cells, or `None` when nothing is visible.
fn to_cells(bounds: Bounds) -> Option<(u16, u16, u16, u16)> {
    let x = bounds.x.max(0.0).round() as u16;
    let y = bounds.y.max(0.0).round() as u16;
    let width = bounds.size.width.get().ceil().max(0.0) as u16;
    let height = bounds.size.height.get().ceil().max(0.0) as u16;
    (width > 0 && height > 0).then_some((x, y, width, height))
}
