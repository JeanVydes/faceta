//! Portable input vocabulary shared by every host.
//!
//! The desktop and terminal hosts both normalize their raw input into these
//! values, so an application handles one set of events regardless of where it
//! runs.

mod router;

pub use router::{Emitted, HitArea, Router, extent, hit_areas, topmost};

/// A normalized key identifier.
///
/// Keys are named after their meaning, not their position, so a remapped
/// keyboard still produces the same logical input.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Key {
    /// A character key, carrying the produced character when printable.
    Character(char),
    /// Enter or Return.
    Enter,
    /// Tab, with Shift producing the reverse direction.
    Tab,
    /// Escape.
    Escape,
    /// Space.
    Space,
    /// Backspace.
    Backspace,
    /// Delete.
    Delete,
    /// Any arrow key.
    Arrow(Direction),
    /// Home.
    Home,
    /// End.
    End,
    /// Page up.
    PageUp,
    /// Page down.
    PageDown,
}

/// A direction along one axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Direction {
    /// Toward the start of the axis.
    Backward,
    /// Toward the end of the axis.
    Forward,
}

/// Modifier state at the time of an event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Modifiers {
    /// Shift is held.
    pub shift: bool,
    /// Control is held.
    pub control: bool,
    /// Alt or Option is held.
    pub alt: bool,
    /// Super, Command, or Windows is held.
    pub super_key: bool,
}

impl Modifiers {
    /// Reports whether no modifier is held.
    pub const fn is_empty(self) -> bool {
        !self.shift && !self.control && !self.alt && !self.super_key
    }
}

/// A pointer position in logical window coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pointer {
    /// Horizontal position in logical units.
    pub x: f32,
    /// Vertical position in logical units.
    pub y: f32,
}

/// A normalized input event.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum InputEvent {
    /// A key was pressed.
    KeyPressed {
        /// Logical key.
        key: Key,
        /// Modifiers held.
        modifiers: Modifiers,
    },
    /// A key was released.
    KeyReleased {
        /// Logical key.
        key: Key,
    },
    /// Text was committed, for example by an input method.
    Text(String),
    /// An input method updated its uncommitted composition.
    Preedit {
        /// Current composition text, empty when the composition was cancelled.
        text: String,
        /// Byte range of the preedit inside `text` that is being composed.
        range: Option<(usize, usize)>,
    },
    /// The pointer moved.
    PointerMoved(Pointer),
    /// A pointer button was pressed.
    PointerPressed(Pointer),
    /// A pointer button was released.
    PointerReleased(Pointer),
    /// The wheel scrolled by a delta in logical units.
    Scrolled {
        /// Vertical delta, positive scrolling down.
        delta_y: f32,
    },
    /// Focus entered or left the window.
    FocusChanged(bool),
    /// The logical surface size changed.
    Resized {
        /// New width.
        width: f32,
        /// New height.
        height: f32,
        /// Device pixels per logical unit.
        scale: f64,
    },
}
