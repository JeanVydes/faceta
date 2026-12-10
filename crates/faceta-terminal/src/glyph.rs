//! Text glyphs for terminals, with an ASCII fallback per capability.
//!
//! A terminal is not guaranteed to render box drawing or geometric shapes, so
//! every decorative glyph has a plain ASCII alternative. The presenter asks for
//! the Unicode form only when the terminal advertises it.

/// A decorative glyph with its ASCII fallback.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Glyph {
    /// The preferred Unicode form.
    pub unicode: &'static str,
    /// The plain ASCII form used when Unicode is unavailable.
    pub ascii: &'static str,
    /// Whether the glyph occupies two cells.
    pub wide: bool,
}

impl Glyph {
    /// Returns the form this terminal can show.
    pub fn resolve(self, unicode: bool) -> &'static str {
        if unicode { self.unicode } else { self.ascii }
    }
}

/// The glyphs a terminal presenter may draw.
pub mod glyphs {
    use super::Glyph;

    /// A vertical edge.
    pub const VERTICAL: Glyph = Glyph {
        unicode: "│",
        ascii: "|",
        wide: false,
    };
    /// A horizontal edge.
    pub const HORIZONTAL: Glyph = Glyph {
        unicode: "─",
        ascii: "-",
        wide: false,
    };
    /// The top-left corner.
    pub const TOP_LEFT: Glyph = Glyph {
        unicode: "┌",
        ascii: "+",
        wide: false,
    };
    /// The top-right corner.
    pub const TOP_RIGHT: Glyph = Glyph {
        unicode: "┐",
        ascii: "+",
        wide: false,
    };
    /// The bottom-left corner.
    pub const BOTTOM_LEFT: Glyph = Glyph {
        unicode: "└",
        ascii: "+",
        wide: false,
    };
    /// The bottom-right corner.
    pub const BOTTOM_RIGHT: Glyph = Glyph {
        unicode: "┘",
        ascii: "+",
        wide: false,
    };
    /// A solid block, used for avatars and badges.
    pub const BLOCK: Glyph = Glyph {
        unicode: "█",
        ascii: "#",
        wide: false,
    };
    /// A light shade, used for progress tracks.
    pub const TRACK: Glyph = Glyph {
        unicode: "░",
        ascii: ".",
        wide: false,
    };
    /// A medium shade, used for progress values.
    pub const FILL: Glyph = Glyph {
        unicode: "▒",
        ascii: ":",
        wide: false,
    };
    /// A bullet.
    pub const DOT: Glyph = Glyph {
        unicode: "•",
        ascii: "*",
        wide: false,
    };
    /// A spark, used for the assistant avatar.
    pub const SPARK: Glyph = Glyph {
        unicode: "✦",
        ascii: "*",
        wide: false,
    };
    /// A left chevron.
    pub const CHEVRON: Glyph = Glyph {
        unicode: "‹",
        ascii: "<",
        wide: false,
    };
    /// A right chevron.
    pub const CHEVRON_RIGHT: Glyph = Glyph {
        unicode: "›",
        ascii: ">",
        wide: false,
    };
    /// A down chevron.
    pub const CHEVRON_DOWN: Glyph = Glyph {
        unicode: "⌄",
        ascii: "v",
        wide: false,
    };
    /// A paperclip.
    pub const CLIP: Glyph = Glyph {
        unicode: "📎",
        ascii: "@",
        wide: true,
    };
    /// A microphone.
    pub const MIC: Glyph = Glyph {
        unicode: "🎤",
        ascii: "m",
        wide: true,
    };
    /// An upward arrow.
    pub const UP: Glyph = Glyph {
        unicode: "↑",
        ascii: "^",
        wide: false,
    };
    /// A downward arrow.
    pub const DOWN: Glyph = Glyph {
        unicode: "↓",
        ascii: "v",
        wide: false,
    };
    /// A copy mark.
    pub const COPY: Glyph = Glyph {
        unicode: "⧉",
        ascii: "c",
        wide: false,
    };
    /// A regenerate mark.
    pub const REDO: Glyph = Glyph {
        unicode: "↻",
        ascii: "r",
        wide: false,
    };
    /// A plus.
    pub const PLUS: Glyph = Glyph {
        unicode: "+",
        ascii: "+",
        wide: false,
    };
    /// A sidebar outline.
    pub const SIDEBAR: Glyph = Glyph {
        unicode: "▤",
        ascii: "=",
        wide: false,
    };
    /// A pen.
    pub const COMPOSE: Glyph = Glyph {
        unicode: "✎",
        ascii: ">",
        wide: false,
    };
    /// A sun.
    pub const SUN: Glyph = Glyph {
        unicode: "☀",
        ascii: "*",
        wide: false,
    };
}
