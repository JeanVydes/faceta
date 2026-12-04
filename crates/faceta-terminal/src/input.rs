//! Terminal input normalization.
//!
//! Raw terminal input is bytes with escape sequences. This module converts
//! them into the same portable keys the desktop host produces, so an
//! application sees one vocabulary on every host.

use faceta_core::input::{Direction, Key, Modifiers};

/// An escape sequence or control byte decoded from a terminal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TerminalKey {
    /// A logical key with its modifiers.
    Key {
        /// Portable key.
        key: Key,
        /// Modifiers held.
        modifiers: Modifiers,
    },
    /// The terminal sent a sequence this build does not know.
    Unknown,
}

/// Decodes one terminal sequence.
///
/// Printable text should be delivered as [`TerminalKey::Key`] with
/// [`Key::Character`]; the caller handles UTF-8 decoding.
pub fn decode(sequence: &str) -> TerminalKey {
    let key = match sequence {
        "\r" | "\n" => Key::Enter,
        "\t" => Key::Tab,
        "\u{1b}" => Key::Escape,
        " " => Key::Space,
        "\u{7f}" => Key::Backspace,
        "\u{1b}[A" => Key::Arrow(Direction::Backward),
        "\u{1b}[B" => Key::Arrow(Direction::Forward),
        "\u{1b}[C" => Key::Arrow(Direction::Forward),
        "\u{1b}[D" => Key::Arrow(Direction::Backward),
        "\u{1b}[H" => Key::Home,
        "\u{1b}[F" => Key::End,
        "\u{1b}[5~" => Key::PageUp,
        "\u{1b}[6~" => Key::PageDown,
        "\u{1b}[3~" => Key::Delete,
        "\u{1b}[Z" => {
            return TerminalKey::Key {
                key: Key::Tab,
                modifiers: Modifiers {
                    shift: true,
                    ..Modifiers::default()
                },
            };
        }
        other => {
            let mut chars = other.chars();
            return match (chars.next(), chars.next()) {
                (Some(ch), None) if !ch.is_control() => TerminalKey::Key {
                    key: Key::Character(ch),
                    modifiers: Modifiers::default(),
                },
                _ => TerminalKey::Unknown,
            };
        }
    };
    TerminalKey::Key {
        key,
        modifiers: Modifiers::default(),
    }
}
