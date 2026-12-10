//! Terminal presentation for Faceta.
//!
//! The terminal host renders the same portable projection as the desktop host
//! into a grid of cells. It owns cell geometry, capability-based styling, and
//! input decoding, and it keeps its output diff measurable.

mod capability;
mod cells;
mod glyph;
mod host;
mod input;
mod layout;
mod output;
mod presenter;

pub use capability::{Capabilities, ResolvedStyle, resolve};
pub use cells::{Cell, Cells};
pub use glyph::{Glyph, glyphs};
pub use host::{Host, encode, terminal_size};
pub use input::{TerminalKey, decode};
pub use layout::{MeasureError, layout};
pub use output::{Diff, RowChange, diff};
pub use presenter::{FrameOptions, draw};
