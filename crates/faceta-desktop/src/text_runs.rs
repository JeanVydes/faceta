//! Text runs for a solved projection, ready for the renderer.
//!
//! Turning nodes into positioned glyph runs is presenter work, not
//! application work: it re-shapes the same content the layout measured, groups
//! glyphs into one run per line, and keeps a bounded cache across frames. An
//! application only decides which nodes carry visible text, through a filter.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use faceta_core::{identity::NodeId, runtime::Snapshot};
use faceta_layout::{LayoutResult, Length};
use faceta_style::TextStyle;

use super::{TextLayout, shape_rich};
use faceta_render::TextRun;

/// How many shaped strings the cache keeps before it is dropped.
const CAPACITY: usize = 512;

/// Collects positioned text runs from a projection.
pub struct TextRuns {
    shaped: BTreeMap<String, TextLayout>,
    /// The text each node showed last time it was drawn, and when it changed.
    seen: BTreeMap<String, (String, Instant)>,
    fade: Duration,
}

impl TextRuns {
    /// Creates a collector without fading.
    pub fn new() -> Self {
        Self {
            shaped: BTreeMap::new(),
            seen: BTreeMap::new(),
            fade: Duration::ZERO,
        }
    }

    /// Sets how long newly changed text stays partially transparent.
    ///
    /// Zero disables fading, which is what a static frame wants.
    pub fn with_fade(mut self, fade: Duration) -> Self {
        self.fade = fade;
        self
    }

    /// Reports whether any text is still fading, so a presenter can ask for
    /// another frame.
    pub fn is_fading(&self) -> bool {
        self.fade > Duration::ZERO && self.seen.values().any(|(_, at)| at.elapsed() < self.fade)
    }

    /// Collects runs for every node the filter accepts.
    ///
    /// The filter sees each node and decides whether its text is painted;
    /// icon-only controls, for instance, are drawn as shapes instead.
    pub fn collect(
        &mut self,
        snapshot: &Snapshot,
        solved: &LayoutResult<NodeId>,
        filter: impl Fn(&faceta_core::view::NodeSnapshot) -> bool,
    ) -> Vec<TextRun> {
        let mut runs: Vec<TextRun> = Vec::new();
        for node in snapshot.nodes() {
            let Some(bounds) = solved.bounds(node.id()).copied() else {
                continue;
            };
            if !filter(node) {
                continue;
            }
            let style = node
                .style()
                .text
                .unwrap_or_else(|| TextStyle::new().size(Length::units(14)));
            // Rich text carries its own per-span styles; a plain node falls
            // back to its accessible name.
            let spans: Vec<(String, TextStyle)> = match node.content() {
                Some(rich) => rich
                    .spans()
                    .iter()
                    .map(|span| (span.text().to_owned(), *span.style()))
                    .collect(),
                None => node
                    .semantics()
                    .map(|semantics| (semantics.name().to_owned(), style))
                    .into_iter()
                    .collect(),
            };
            if spans.iter().all(|(text, _)| text.trim().is_empty()) {
                continue;
            }
            let padding = node.layout().padding;
            let width =
                (bounds.size.width.get() - padding.left.get() - padding.right.get()).max(0.0);
            if width == 0.0 || bounds.size.height.get() == 0.0 {
                continue;
            }
            let available = Length::new(width).unwrap_or(Length::ZERO);
            let plain: String = spans.iter().map(|(text, _)| text.as_str()).collect();
            let cache_key = format!("{spans:?}|{width}");
            if self.shaped.len() >= CAPACITY {
                self.shaped.clear();
            }
            if !self.shaped.contains_key(&cache_key) {
                let Ok(shaped) = shape_rich(&spans, available) else {
                    continue;
                };
                self.shaped.insert(cache_key.clone(), shaped);
            }
            // The fade updates `seen`, so it runs before the shaped entry is
            // borrowed for the rest of the loop body.
            let fade = self.fade_at(node.path().as_str(), &plain);
            let Some(shaped) = self.shaped.get(&cache_key) else {
                continue;
            };
            let (text_width, text_height) = shaped.size();
            // Horizontal alignment comes from the text style; vertical
            // alignment follows the row's own cross-axis alignment.
            let x = bounds.x
                + padding.left.get()
                + match style.align {
                    faceta_style::Align::Center => (width - text_width).max(0.0) / 2.0,
                    faceta_style::Align::End => (width - text_width).max(0.0),
                    _ => 0.0,
                };
            let centered = matches!(
                node.layout().flow,
                faceta_layout::Flow::Flex(flex) if flex.align == faceta_style::Align::Center
            );
            let y = bounds.y
                + if centered {
                    (bounds.size.height.get() - text_height).max(0.0) / 2.0
                } else {
                    padding.top.get()
                };
            // A run carries one origin, so glyphs may only merge into a run
            // this node started: consecutive nodes often share font, size, and
            // color, and merging across them would paint the later node's
            // glyphs at the earlier node's origin.
            let first_run = runs.len();
            // A fading node fades as a whole; splitting the alpha inside one
            // line left the last glyphs dimmer than the rest of the words.
            for glyph in &shaped.glyphs {
                let color = if fade < 1.0 {
                    let alpha = (255.0 * fade).max(40.0) as u8;
                    glyph.color.with_alpha(alpha)
                } else {
                    glyph.color
                };
                let same_node = runs.len() > first_run;
                match runs.last_mut() {
                    Some(run)
                        if same_node
                            && run.font == glyph.font
                            && run.size.to_bits() == glyph.size.to_bits()
                            && run.color == color =>
                    {
                        run.glyphs.push((glyph.id, glyph.x, glyph.y));
                    }
                    _ => runs.push(TextRun {
                        font: glyph.font.clone(),
                        size: glyph.size,
                        color,
                        glyphs: vec![(glyph.id, glyph.x, glyph.y)],
                        origin: (x, y),
                    }),
                }
            }
        }
        runs
    }

    /// Returns the fade progress of one node's text.
    fn fade_at(&mut self, path: &str, text: &str) -> f32 {
        if self.fade == Duration::ZERO {
            return 1.0;
        }
        match self.seen.get_mut(path) {
            Some((previous, at)) if previous != text => {
                *previous = text.to_owned();
                *at = Instant::now();
                0.0
            }
            Some((_, at)) => (at.elapsed().as_secs_f32() / self.fade.as_secs_f32()).clamp(0.0, 1.0),
            None => {
                // First sighting has nothing to fade from: a frame that never
                // redraws again would otherwise keep the initial alpha.
                self.seen.insert(
                    path.to_owned(),
                    (text.to_owned(), Instant::now() - self.fade),
                );
                1.0
            }
        }
    }
}

impl Default for TextRuns {
    fn default() -> Self {
        Self::new()
    }
}
