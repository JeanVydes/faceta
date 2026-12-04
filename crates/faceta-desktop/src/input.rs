//! winit input normalization.
//!
//! The portable vocabulary lives in `faceta_core::input`. This module only
//! maps raw winit key codes onto it.

pub use faceta_core::input::{Direction, InputEvent, Key, Modifiers, Pointer};

/// Maps a raw key code and modifiers to a logical key.
///
/// Unknown keys return `None` so a host can ignore them explicitly instead of
/// inventing a key.
pub fn normalize(code: &str, text: Option<char>, modifiers: Modifiers) -> Option<Key> {
    let key = match code {
        "Enter" | "NumpadEnter" => Key::Enter,
        "Tab" => Key::Tab,
        "Escape" => Key::Escape,
        "Space" => Key::Space,
        "Backspace" => Key::Backspace,
        "Delete" => Key::Delete,
        "Home" => Key::Home,
        "End" => Key::End,
        "PageUp" => Key::PageUp,
        "PageDown" => Key::PageDown,
        "ArrowLeft" => Key::Arrow(Direction::Backward),
        "ArrowRight" => Key::Arrow(Direction::Forward),
        "ArrowUp" => Key::Arrow(Direction::Backward),
        "ArrowDown" => Key::Arrow(Direction::Forward),
        _ => match text {
            Some(ch) if !modifiers.control && !modifiers.super_key => Key::Character(ch),
            _ => return None,
        },
    };
    Some(key)
}
