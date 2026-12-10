//! Cell layout for terminal presentation.
//!
//! A terminal is a grid of cells. Text is placed by display width, so wide
//! characters occupy two cells and combining marks attach to the previous
//! cell instead of taking one of their own.

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use faceta_style::Color;

/// One terminal cell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cell {
    /// Grapheme cluster shown in this cell, or empty for a continuation.
    pub text: String,
    /// Foreground color, or the terminal default.
    pub foreground: Option<Color>,
    /// Background color, or the terminal default.
    pub background: Option<Color>,
    /// Whether the cell is drawn with a heavier stroke.
    pub bold: bool,
    /// Whether the cell is a continuation of a wide grapheme to its left.
    pub continuation: bool,
}

impl Cell {
    /// An empty default cell.
    pub fn blank() -> Self {
        Self {
            text: String::new(),
            foreground: None,
            background: None,
            bold: false,
            continuation: false,
        }
    }

    /// A cell holding one grapheme.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::blank()
        }
    }

    /// Sets the background color.
    pub fn on(mut self, color: Color) -> Self {
        self.background = Some(color);
        self
    }

    /// Sets the foreground color.
    pub fn with(mut self, color: Color) -> Self {
        self.foreground = Some(color);
        self
    }

    /// Draws the cell with a heavier stroke.
    pub fn bold(mut self) -> Self {
        self.bold = true;
        self
    }
}

/// A grid of cells with an explicit extent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cells {
    width: u16,
    height: u16,
    cells: Vec<Cell>,
}

impl Cells {
    /// Creates a blank grid.
    pub fn new(width: u16, height: u16) -> Self {
        let capacity = usize::from(width) * usize::from(height);
        Self {
            width,
            height,
            cells: vec![Cell::blank(); capacity],
        }
    }

    /// Returns the grid width in cells.
    pub fn width(&self) -> u16 {
        self.width
    }

    /// Returns the grid height in cells.
    pub fn height(&self) -> u16 {
        self.height
    }

    /// Returns a cell, or `None` outside the grid.
    pub fn get(&self, x: u16, y: u16) -> Option<&Cell> {
        let index = usize::from(y).checked_mul(usize::from(self.width))? + usize::from(x);
        self.cells.get(index)
    }

    /// Writes one cell, ignoring coordinates outside the grid.
    ///
    /// A wide grapheme spans two cells, so overwriting either half clears the
    /// other: leaving half of the pair behind makes the terminal print a
    /// broken glyph.
    pub fn set(&mut self, x: u16, y: u16, cell: Cell) {
        if y >= self.height || x >= self.width {
            return;
        }
        let index = usize::from(y) * usize::from(self.width) + usize::from(x);
        let was_continuation = self
            .cells
            .get(index)
            .is_some_and(|entry| entry.continuation);
        let wide_start = self
            .cells
            .get(index + 1)
            .is_some_and(|entry| entry.continuation);
        if was_continuation && x > 0 {
            let previous = index - 1;
            if let Some(entry) = self.cells.get_mut(previous) {
                entry.text.clear();
            }
        }
        if wide_start && let Some(entry) = self.cells.get_mut(index + 1) {
            *entry = Cell::blank();
        }
        if let Some(entry) = self.cells.get_mut(index) {
            *entry = cell;
        }
    }

    /// Writes text starting at a cell, clipping at the right edge.
    ///
    /// Returns the number of cells consumed.
    pub fn write(&mut self, x: u16, y: u16, text: &str) -> u16 {
        let mut column = x;
        for grapheme in text.graphemes(true) {
            let width = UnicodeWidthStr::width(grapheme).max(1) as u16;
            if column >= self.width {
                break;
            }
            if width >= 2 {
                // A wide grapheme needs both cells; at the right edge it would
                // leave half a glyph, so it is dropped instead.
                if column.saturating_add(1) >= self.width {
                    break;
                }
                self.set(column, y, Cell::new(grapheme));
                self.set(
                    column.saturating_add(1),
                    y,
                    Cell {
                        continuation: true,
                        ..Cell::blank()
                    },
                );
            } else if grapheme.width() == 0 {
                // A combining mark attaches to the previous cell.
                if let Some(previous) = column.checked_sub(1)
                    && let Some(cell) = self.get_mut(previous, y)
                {
                    cell.text.push_str(grapheme);
                }
            } else {
                self.set(column, y, Cell::new(grapheme));
            }
            column = column.saturating_add(width);
        }
        column.saturating_sub(x)
    }

    /// Fills a rectangle with a background color.
    pub fn fill(&mut self, x: u16, y: u16, width: u16, height: u16, color: Color) {
        for row in y..y.saturating_add(height).min(self.height) {
            for column in x..x.saturating_add(width).min(self.width) {
                if let Some(cell) = self.get_mut(column, row) {
                    cell.background = Some(color);
                }
            }
        }
    }

    fn get_mut(&mut self, x: u16, y: u16) -> Option<&mut Cell> {
        let index = usize::from(y).checked_mul(usize::from(self.width))? + usize::from(x);
        self.cells.get_mut(index)
    }

    /// Reports cells where a wide grapheme lost half of its pair.
    ///
    /// A broken pair makes a terminal print a replacement glyph, so a
    /// presenter can assert the invariant after drawing.
    pub fn broken_wide(&self) -> Vec<(u16, u16)> {
        let mut broken = Vec::new();
        for row in 0..self.height {
            for column in 0..self.width {
                let Some(cell) = self.get(column, row) else {
                    continue;
                };
                let wide = UnicodeWidthStr::width(cell.text.as_str()) >= 2;
                let next = self.get(column.saturating_add(1), row);
                let orphan_start = wide && !next.is_some_and(|next| next.continuation);
                let orphan_continuation = cell.continuation
                    && (column == 0
                        || self
                            .get(column.saturating_sub(1), row)
                            .is_some_and(|previous| previous.text.is_empty()));
                if orphan_start || orphan_continuation {
                    broken.push((column, row));
                }
            }
        }
        broken
    }

    /// Renders the grid as plain lines of text, one per row.
    pub fn lines(&self) -> Vec<String> {
        (0..self.height)
            .map(|row| {
                (0..self.width)
                    .filter_map(|column| self.get(column, row))
                    .filter(|cell| !cell.continuation)
                    .map(|cell| cell.text.as_str())
                    .collect()
            })
            .collect()
    }
}
