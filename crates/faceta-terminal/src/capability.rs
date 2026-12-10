//! Terminal capabilities and the style subset they allow.
//!
//! A terminal advertises what it can show. Faceta degrades explicitly: an
//! unsupported color becomes the default, an unsupported attribute is dropped,
//! and the caller can always ask what was actually applied.

use faceta_style::Color;

/// What a terminal can display.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Capabilities {
    /// Supports 24-bit color.
    pub true_color: bool,
    /// Supports the 256-color palette.
    pub ansi_256: bool,
    /// Supports basic 16 colors.
    pub ansi_16: bool,
    /// Supports bold text.
    pub bold: bool,
    /// Supports underlined text.
    pub underline: bool,
    /// Supports reverse video.
    pub reverse: bool,
    /// Supports box drawing, shades, and other non-ASCII symbols.
    pub unicode: bool,
}

impl Capabilities {
    /// A plain terminal with no styling.
    pub const PLAIN: Self = Self {
        true_color: false,
        ansi_256: false,
        ansi_16: false,
        bold: false,
        underline: false,
        reverse: false,
        unicode: false,
    };

    /// A modern terminal with full color and common attributes.
    pub const FULL: Self = Self {
        true_color: true,
        ansi_256: true,
        ansi_16: true,
        bold: true,
        underline: true,
        reverse: true,
        unicode: true,
    };

    /// Detects capabilities from environment variables, defaulting to plain.
    pub fn detect() -> Self {
        match std::env::var("COLORTERM") {
            Ok(value) if value.contains("truecolor") || value.contains("24bit") => Self::FULL,
            _ => match std::env::var("TERM") {
                Ok(term) if term != "dumb" && !term.is_empty() => Self {
                    ansi_16: true,
                    bold: true,
                    underline: true,
                    unicode: !matches!(term.as_str(), "dumb" | "linux"),
                    ..Self::PLAIN
                },
                _ => Self::PLAIN,
            },
        }
    }
}

/// A style resolved against a terminal's capabilities.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ResolvedStyle {
    /// Foreground color that will actually be emitted.
    pub foreground: Option<Color>,
    /// Background color that will actually be emitted.
    pub background: Option<Color>,
    /// Whether bold survives.
    pub bold: bool,
    /// Whether underline survives.
    pub underline: bool,
    /// Whether reverse video survives.
    pub reverse: bool,
}

/// Degrades a requested style to what the terminal supports.
pub fn resolve(
    foreground: Option<Color>,
    background: Option<Color>,
    bold: bool,
    underline: bool,
    reverse: bool,
    capabilities: Capabilities,
) -> ResolvedStyle {
    ResolvedStyle {
        foreground: color(foreground, capabilities),
        background: color(background, capabilities),
        bold: bold && capabilities.bold,
        underline: underline && capabilities.underline,
        reverse: reverse && capabilities.reverse,
    }
}

fn color(requested: Option<Color>, capabilities: Capabilities) -> Option<Color> {
    let color = requested?;
    if capabilities.true_color {
        return Some(color);
    }
    if capabilities.ansi_256 || capabilities.ansi_16 {
        // Approximate to the nearest of the eight basic colors.
        let channels = [color.red(), color.green(), color.blue()];
        let rounded: Vec<u8> = channels
            .iter()
            .map(|channel| if *channel >= 128 { 255 } else { 0 })
            .collect();
        return match rounded.as_slice() {
            [red, green, blue] => Some(Color::rgb(*red, *green, *blue)),
            _ => None,
        };
    }
    None
}
