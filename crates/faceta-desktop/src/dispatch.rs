//! One dispatcher for every source of a semantic action.
//!
//! Physical input, accessibility requests, agent commands, and headless tests
//! all produce the same [`Intent`]. Shortcuts and tab traversal are resolved
//! here, before the runtime validates the target against its committed state.

use faceta_core::{identity::NodeId, interaction::Focus, runtime::ActionRequest, view::Action};

pub use faceta_core::input::{Direction, InputEvent, Key, Modifiers};

/// A requested interaction, independent of where it came from.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Intent {
    /// Activate the focused control.
    Activate,
    /// Move focus to the next or previous tab stop.
    Tab(Direction),
    /// Move focus in a spatial direction.
    MoveFocus(Direction),
    /// Activate a specific retained node, as an agent or test would.
    ActivateNode(NodeId),
    /// Send an edit command to the focused control.
    Edit(EditIntent),
    /// Scroll the focused container.
    Scroll(f32),
}

/// An editing intent produced by keyboard input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum EditIntent {
    /// Insert a character.
    Insert(char),
    /// Delete backwards.
    Backspace,
    /// Delete forwards.
    Delete,
    /// Move the caret.
    Left,
    /// Move the caret.
    Right,
    /// Move to the start.
    Home,
    /// Move to the end.
    End,
}

/// Where an intent came from, kept for diagnostics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Source {
    /// Keyboard or pointer input.
    Input,
    /// An accessibility request from a platform bridge.
    Accessibility,
    /// An agent through the control API.
    Agent,
    /// A test harness.
    Test,
}

/// A resolved action ready for the runtime.
#[derive(Clone, Debug, PartialEq)]
pub struct Dispatch {
    /// Where the request came from.
    pub source: Source,
    /// What was requested.
    pub intent: Intent,
}

impl Dispatch {
    /// Wraps an intent with its source.
    pub fn new(source: Source, intent: Intent) -> Self {
        Self { source, intent }
    }

    /// Resolves this dispatch to an action request for a node.
    ///
    /// The request carries the observed revision, so the runtime rejects it
    /// if the control changed in the meantime.
    pub fn request(&self, target: NodeId, revision: Revision) -> Option<ActionRequest> {
        let action = match self.intent {
            Intent::Activate | Intent::ActivateNode(_) => Action::Activate,
            _ => return None,
        };
        Some(ActionRequest::new(target, action).at_revision(revision))
    }
}

/// A revision re-exported for dispatch construction.
pub use faceta_core::runtime::Revision;

/// Translates normalized input into intents using current focus.
pub fn from_input(event: &InputEvent, focus: &Focus) -> Option<Intent> {
    match event {
        InputEvent::KeyPressed { key, modifiers } => from_key(*key, *modifiers, focus),
        _ => None,
    }
}

fn from_key(key: Key, modifiers: Modifiers, focus: &Focus) -> Option<Intent> {
    if key == Key::Tab {
        return Some(Intent::Tab(if modifiers.shift {
            Direction::Backward
        } else {
            Direction::Forward
        }));
    }
    match key {
        Key::Enter | Key::Space => Some(Intent::Activate),
        Key::Escape => Some(Intent::MoveFocus(Direction::Backward)),
        Key::Arrow(direction) => Some(Intent::MoveFocus(direction)),
        Key::Backspace => Some(Intent::Edit(EditIntent::Backspace)),
        Key::Delete => Some(Intent::Edit(EditIntent::Delete)),
        Key::Home => Some(Intent::Edit(EditIntent::Home)),
        Key::End => Some(Intent::Edit(EditIntent::End)),
        Key::Character(ch) if !modifiers.control && !modifiers.super_key => {
            Some(Intent::Edit(EditIntent::Insert(ch)))
        }
        _ => {
            let _ = focus;
            None
        }
    }
}

/// Applies tab traversal to the focus state.
pub fn tab(focus: &mut Focus, direction: Direction) -> Option<NodeId> {
    let next = focus.next_tab(direction == Direction::Forward)?;
    focus.focus(next).ok()?;
    Some(next)
}
