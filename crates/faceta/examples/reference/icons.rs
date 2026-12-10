//! Icons for the reference app, parsed from SVG markup.
//!
//! This is an application concern: `faceta-svg` parses the markup and
//! `faceta-render` draws the resulting paths. Nothing here is built into the
//! framework.

use faceta::{desktop::faceta_render, icon::Path, layout::Bounds, style::Color, svg::Svg};

/// The icon markup, mirroring the inline SVGs in Chat.html.
const SOURCES: &[(&str, &str)] = &[
    (
        "plus",
        r#"<svg viewBox="0 0 24 24"><path d="M12 5v14M5 12h14"/></svg>"#,
    ),
    (
        "chevron",
        r#"<svg viewBox="0 0 24 24"><path d="M6 9l6 6 6-6"/></svg>"#,
    ),
    (
        "up",
        r#"<svg viewBox="0 0 24 24"><path d="M7 11l4-8a2 2 0 012 2v4h6a2 2 0 012 2l-1 7a2 2 0 01-2 2H7zM3 11h4v10H3z"/></svg>"#,
    ),
    (
        "down",
        r#"<svg viewBox="0 0 24 24"><path d="M17 13l-4 8a2 2 0 01-2-2v-4H5a2 2 0 01-2-2l1-7a2 2 0 012-2h12zM21 3h-4v10h4z"/></svg>"#,
    ),
    (
        "re",
        r#"<svg viewBox="0 0 24 24"><path d="M20 11a8 8 0 10-2.3 5.7M20 4v7h-7"/></svg>"#,
    ),
    (
        "sidebar",
        r#"<svg viewBox="0 0 24 24"><rect x="3" y="4" width="18" height="16" rx="3"/><path d="M9 4v16"/></svg>"#,
    ),
    (
        "compose",
        r#"<svg viewBox="0 0 24 24"><path d="M12 20h9M16.5 3.5a2.1 2.1 0 013 3L7 19l-4 1 1-4z"/></svg>"#,
    ),
    (
        "sun",
        r#"<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"/></svg>"#,
    ),
    (
        "attach",
        r#"<svg viewBox="0 0 24 24"><path d="M21 12l-8.5 8.5a5 5 0 01-7-7L14 5a3.3 3.3 0 014.7 4.7L10 18.4a1.7 1.7 0 01-2.4-2.4L15 8.6"/></svg>"#,
    ),
    (
        "mic",
        r#"<svg viewBox="0 0 24 24"><rect x="9" y="3" width="6" height="12" rx="3"/><path d="M5 11a7 7 0 0014 0M12 18v3"/></svg>"#,
    ),
    (
        "send",
        r#"<svg viewBox="0 0 24 24"><path d="M12 19V5M5 12l7-7 7 7"/></svg>"#,
    ),
    (
        "spark",
        r#"<svg viewBox="0 0 24 24"><path d="M12 3v4M12 17v4M3 12h4M17 12h4M6 6l2.5 2.5M15.5 15.5L18 18M18 6l-2.5 2.5M8.5 15.5L6 18"/></svg>"#,
    ),
    (
        "copy",
        r#"<svg viewBox="0 0 24 24"><rect x="9" y="9" width="11" height="11" rx="2"/><path d="M5 15V6a2 2 0 012-2h9"/></svg>"#,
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

/// Draws one icon centered in a box.
pub fn draw(
    set: &Set,
    name: &str,
    bounds: Bounds,
    size: f32,
    color: Color,
) -> Vec<faceta_render::Shape> {
    let size = size.min(bounds.size.width.get());
    let origin = (
        bounds.x + (bounds.size.width.get() - size) / 2.0,
        bounds.y + (bounds.size.height.get() - size) / 2.0,
    );
    shapes(set.get(name), origin, size, color)
}
