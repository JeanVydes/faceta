//! Icons for the reference app, parsed from SVG markup.
//!
//! This is an application concern: `faceta-svg` parses the markup and
//! `faceta-render` draws the resulting paths. Nothing here is built into the
//! framework.

use faceta::{desktop::faceta_render, icon::Path, layout::Bounds, style::Color, svg::Svg};

use crate::palette::MUTE;

/// The icon markup used by the sidebar and header.
const SOURCES: [(&str, &str); 4] = [
    (
        "sidebar",
        r#"<svg viewBox="0 0 24 24"><rect x="3" y="4" width="18" height="16" rx="3"/><path d="M9 4v16"/></svg>"#,
    ),
    (
        "search",
        r#"<svg viewBox="0 0 24 24"><circle cx="11" cy="11" r="7"/><path d="M20 20l-3.5-3.5"/></svg>"#,
    ),
    (
        "compose",
        r#"<svg viewBox="0 0 24 24"><path d="M12 20h9M16.5 3.5a2.1 2.1 0 013 3L7 19l-4 1 1-4z"/></svg>"#,
    ),
    (
        "sun",
        r#"<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2"/></svg>"#,
    ),
];

/// Parsed icon paths by name.
pub struct Set {
    entries: Vec<(&'static str, Vec<Path>)>,
}

impl Set {
    /// Parses every source once.
    pub fn new() -> Self {
        let entries = SOURCES
            .iter()
            .map(|(name, markup)| {
                let paths = Svg::parse(markup).map(|svg| svg.paths).unwrap_or_default();
                (*name, paths)
            })
            .collect();
        Self { entries }
    }

    /// Returns the paths of one icon.
    pub fn get(&self, name: &str) -> &[Path] {
        self.entries
            .iter()
            .find(|(entry, _)| *entry == name)
            .map(|(_, paths)| paths.as_slice())
            .unwrap_or(&[])
    }
}

impl Default for Set {
    fn default() -> Self {
        Self::new()
    }
}

/// The icon size in logical units, matching the reference's `18px`.
pub const ICON_SIZE: f32 = 18.0;

/// Builds stroked shapes for one icon at an origin.
pub fn shapes(
    icon: &[Path],
    origin: (f32, f32),
    size: f32,
    color: Color,
) -> Vec<faceta_render::Shape> {
    icon.iter()
        .map(|path| {
            // Scale the 24-unit view box to the requested size.
            let scale = size / 24.0;
            let scaled = Path::commands_scaled(path, scale);
            faceta_render::Shape::from_path(&scaled, origin, color, 1.5)
        })
        .collect()
}

/// Draws the sidebar icon set down the left edge of a bounds.
pub fn draw(set: &Set, bounds: Bounds, size: f32) -> Vec<faceta_render::Shape> {
    let mut result = Vec::new();
    let names = ["sidebar", "search", "compose", "sun"];
    for (index, name) in names.iter().enumerate() {
        let y = bounds.y + 10.0 + index as f32 * 34.0;
        let x = bounds.x + bounds.size.width.get() - size - 12.0;
        result.extend(shapes(set.get(name), (x, y), size, MUTE));
    }
    result
}
