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
    pub fn set(&mut self, x: u16, y: u16, cell: Cell) {
        let index = usize::from(y).saturating_mul(usize::from(self.width)) + usize::from(x);
        if y < self.height
            && x < self.width
            && let Some(entry) = self.cells.get_mut(index)
        {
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
