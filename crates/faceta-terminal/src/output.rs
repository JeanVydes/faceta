//! Terminal output diffing.
//!
//! Redrawing only the cells that changed keeps output proportional to the
//! change, and measuring buffer construction separately from the emitted
//! bytes keeps that cost visible.

use super::cells::Cells;

/// The changed cells between two buffers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diff {
    /// One entry per row that has changes.
    pub rows: Vec<RowChange>,
}

/// A changed row with its first and last changed columns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowChange {
    /// Row index.
    pub row: u16,
    /// First changed column, inclusive.
    pub start: u16,
    /// Last changed column, inclusive.
    pub end: u16,
    /// Text of the changed span, wide cells already collapsed.
    pub text: String,
}

impl Diff {
    /// Reports whether nothing changed.
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// Counts the cells that will be rewritten.
    pub fn changed_cells(&self) -> usize {
        self.rows
            .iter()
            .map(|row| usize::from(row.end.saturating_sub(row.start)) + 1)
            .sum()
    }
}

/// Computes the cell difference between the previous and next buffer.
///
/// Both buffers must share their extent; a size change is a full redraw.
pub fn diff(previous: &Cells, next: &Cells) -> Diff {
    if previous.width() != next.width() || previous.height() != next.height() {
        let rows = (0..next.height())
            .map(|row| RowChange {
                row,
                start: 0,
                end: next.width().saturating_sub(1),
                text: next
                    .lines()
                    .get(usize::from(row))
                    .cloned()
                    .unwrap_or_default(),
            })
            .collect();
        return Diff { rows };
    }

    let mut rows = Vec::new();
    for row in 0..next.height() {
        let mut start = None;
        let mut end = 0;
        for column in 0..next.width() {
            if previous.get(column, row) != next.get(column, row) {
                start.get_or_insert(column);
                end = column;
            }
        }
        if let Some(start) = start {
            let text = (start..=end)
                .filter_map(|column| next.get(column, row))
                .filter(|cell| !cell.continuation)
                .map(|cell| cell.text.as_str())
                .collect();
            rows.push(RowChange {
                row,
                start,
                end,
                text,
            });
        }
    }
    Diff { rows }
}
