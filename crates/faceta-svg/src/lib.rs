//! A bounded SVG subset for icons.
//!
//! This is not a general SVG engine and it never fetches anything. It parses
//! a small, typed subset of the markup an icon set uses: `svg`, `g`, `path`,
//! `rect`, `circle`, `ellipse`, `line`, and `polyline`, with the presentation
//! attributes Faceta can draw. Anything outside that subset is reported as an
//! error instead of being silently ignored.

mod parse;

pub use parse::SvgError;

use faceta_icon::Path;

/// An icon parsed from SVG markup.
#[derive(Clone, Debug, PartialEq)]
pub struct Svg {
    /// View box width and height, used to scale the paths.
    pub width: f32,
    /// View box height.
    pub height: f32,
    /// Every drawable path in document order.
    pub paths: Vec<Path>,
    /// Whether the paths are filled (default) or stroked.
    pub filled: bool,
}

impl Svg {
    /// Parses the supported subset of an SVG document.
    ///
    /// # Errors
    ///
    /// Returns a typed error for malformed markup, an unsupported element, or
    /// an invalid number.
    pub fn parse(markup: &str) -> Result<Self, SvgError> {
        parse::parse(markup)
    }
}
