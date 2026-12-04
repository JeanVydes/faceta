//! Icons as application-defined data.
//!
//! Faceta ships no icon catalog. An application or icon set defines its own
//! icons either as vector paths or as a font glyph, registers them, and looks
//! them up by name. The crate only owns the definition, the registry, and the
//! geometry, so any source (an SVG file, a generated path, an icon font) can
//! feed it without adding built-ins.

mod path;
mod registry;

pub use path::{Command, Path, PathBuilder, Rect};
pub use registry::{Icon, IconError, IconSet, Source};
