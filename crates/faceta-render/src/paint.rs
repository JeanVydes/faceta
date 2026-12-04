//! Paint lists and damage for a published projection.
//!
//! A painted box records exactly what a presenter needs to draw one node:
//! its resolved box and its declared appearance. Damage is the union of the
//! old and new boxes of every changed node.

use faceta_core::{
    identity::NodeId,
    runtime::Snapshot,
    view::{Bounds, LayoutResult},
};
use faceta_style::{Border, Color, Insets, Length};

/// One painted box in the scene.
#[derive(Clone, Debug, PartialEq)]
pub struct Painted {
    /// Retained node this box belongs to.
    pub node: NodeId,
    /// Resolved box in logical units.
    pub bounds: Bounds,
    /// Fill behind the content.
    pub background: Option<Color>,
    /// Outline around the box.
    pub border: Option<Border>,
    /// Corner rounding.
    pub radius: Insets<Length>,
    /// Layer opacity.
    pub opacity: f32,
    /// Shadows behind the box, outermost first.
    pub shadows: Vec<faceta_style::Shadow>,
    /// Gradient fill instead of the background.
    pub gradient: Option<faceta_style::Gradient>,
    /// Whether this box clips its children.
    pub clips: bool,
}

/// A shaped run of text positioned in the scene.
#[derive(Clone, Debug, PartialEq)]
pub struct TextRun {
    /// Font file the glyphs belong to.
    pub font: parley::FontData,
    /// Em size in logical units.
    pub size: f32,
    /// Fill color.
    pub color: Color,
    /// Glyphs with their layout-space origins.
    pub glyphs: Vec<(u16, f32, f32)>,
    /// Offset applied to every glyph.
    pub origin: (f32, f32),
}

/// A vector outline painted in the scene.
///
/// Paths come from `faceta-icon`, so any icon or custom shape can be drawn
/// without the renderer knowing what an icon is.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    /// Commands in logical units.
    pub commands: Vec<(u8, [f32; 6])>,
    /// Origin added to every point.
    pub origin: (f32, f32),
    /// Fill color.
    pub color: Color,
    /// Stroke width, or zero to fill.
    pub stroke: f32,
}

impl Shape {
    /// Builds a shape from an icon path.
    pub fn from_path(
        path: &faceta_icon::Path,
        origin: (f32, f32),
        color: Color,
        stroke: f32,
    ) -> Self {
        let commands = path
            .commands()
            .iter()
            .map(|command| match *command {
                faceta_icon::Command::MoveTo { x, y } => (0, [x, y, 0.0, 0.0, 0.0, 0.0]),
                faceta_icon::Command::LineTo { x, y } => (1, [x, y, 0.0, 0.0, 0.0, 0.0]),
                faceta_icon::Command::CurveTo {
                    x1,
                    y1,
                    x2,
                    y2,
                    x,
                    y,
                } => (2, [x1, y1, x2, y2, x, y]),
                faceta_icon::Command::Close => (3, [0.0; 6]),
                // The vocabulary is non_exhaustive: unknown commands are
                // skipped rather than guessed.
                _ => (3, [0.0; 6]),
            })
            .collect();
        Self {
            commands,
            origin,
            color,
            stroke,
        }
    }
}

/// An RGBA8 image placed in the scene.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    /// Width in device pixels.
    pub width: u32,
    /// Height in device pixels.
    pub height: u32,
    /// RGBA8 pixels, row major.
    pub pixels: Vec<u8>,
    /// Placement origin in logical units.
    pub origin: (f32, f32),
}

/// Returns the painted boxes whose bounds intersect a viewport.
///
/// Culling keeps work proportional to what is visible: an offscreen subtree is
/// skipped before it is painted or uploaded.
pub fn cull(painted: &[Painted], viewport: Bounds) -> Vec<Painted> {
    painted
        .iter()
        .filter(|box_| intersects(box_.bounds, viewport))
        .cloned()
        .collect()
}

fn intersects(a: Bounds, b: Bounds) -> bool {
    let right = a.x + a.size.width.get();
    let bottom = a.y + a.size.height.get();
    let b_right = b.x + b.size.width.get();
    let b_bottom = b.y + b.size.height.get();
    a.x < b_right && b.x < right && a.y < b_bottom && b.y < bottom
}

/// A captured raster image.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Capture {
    /// Width in device pixels.
    pub width: u32,
    /// Height in device pixels.
    pub height: u32,
    /// RGBA8 pixels, row major.
    pub pixels: Vec<u8>,
}

impl Capture {
    /// Returns the pixel at a coordinate as RGBA.
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let offset = (y as usize)
            .checked_mul(self.width as usize)?
            .checked_add(x as usize)?
            .checked_mul(4)?;
        let slice = self.pixels.get(offset..offset + 4)?;
        let [red, green, blue, alpha] = <[u8; 4]>::try_from(slice).ok()?;
        Some([red, green, blue, alpha])
    }

    /// Counts pixels whose alpha is not fully transparent.
    pub fn painted(&self) -> usize {
        self.pixels
            .chunks_exact(4)
            .filter(|pixel| pixel.get(3).copied().unwrap_or(0) > 0)
            .count()
    }
}

/// Builds the list of boxes to paint from a snapshot and its layout.
pub fn paint_boxes(snapshot: &Snapshot, layout: &LayoutResult<NodeId>) -> Vec<Painted> {
    let mut painted = Vec::new();
    for node in snapshot.nodes() {
        let Some(bounds) = layout.bounds(node.id()).copied() else {
            continue;
        };
        let style = node.style();
        painted.push(Painted {
            node: node.id(),
            bounds,
            background: style.background,
            border: style.border,
            radius: style.corner_radius,
            opacity: style.opacity,
            shadows: style.shadows.clone(),
            gradient: style.gradient.clone(),
            clips: style.overflow == faceta_style::Overflow::Hidden || node.layout().clips,
        });
    }
    painted
}

/// Computes the damage between two painted lists.
///
/// The damage is the union of the old and new boxes of every changed node, so
/// a moved or resized box repaints both where it was and where it is.
pub fn damage(previous: &[Painted], next: &[Painted]) -> Vec<Bounds> {
    let old: std::collections::BTreeMap<_, _> = previous
        .iter()
        .map(|painted| (painted.node, painted))
        .collect();
    let mut regions = Vec::new();
    for painted in next {
        match old.get(&painted.node) {
            Some(before) if *before == painted => {}
            Some(before) => {
                regions.push(before.bounds);
                regions.push(painted.bounds);
            }
            None => regions.push(painted.bounds),
        }
    }
    for before in previous {
        if !next.iter().any(|painted| painted.node == before.node) {
            regions.push(before.bounds);
        }
    }
    regions
}
