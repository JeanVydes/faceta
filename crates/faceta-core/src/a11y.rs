//! Accessible metadata that a composed control advertises.
//!
//! Accessibility is derived from the composition itself: the author states
//! what the element means, which actions it offers, and whether its value is
//! sensitive. Nothing here knows about a platform bridge.

use crate::view::{Action, SemanticRole};

/// An accessible description attached to a node.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Accessibility {
    role: Option<SemanticRole>,
    label: Option<String>,
    hint: Option<String>,
    state: State,
    sensitive: bool,
}

/// The state an element exposes to assistive technology.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    /// The element accepts interaction.
    pub enabled: bool,
    /// The element's value is currently selected or checked.
    pub selected: bool,
    /// The element is expanded, for disclosure controls.
    pub expanded: bool,
}

impl Accessibility {
    /// Creates a description for an element with a role.
    pub fn new(role: SemanticRole) -> Self {
        Self {
            role: Some(role),
            state: State {
                enabled: true,
                ..State::default()
            },
            ..Self::default()
        }
    }

    /// Sets the accessible name, overriding the visible text.
    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Sets a short usage hint.
    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// Sets whether interaction is available.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.state.enabled = enabled;
        self
    }

    /// Marks the element as selected or checked.
    pub fn selected(mut self, selected: bool) -> Self {
        self.state.selected = selected;
        self
    }

    /// Marks the element as expanded.
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.state.expanded = expanded;
        self
    }

    /// Marks the element's value as sensitive.
    ///
    /// Sensitive values are omitted from default snapshots and diagnostics.
    pub fn sensitive(mut self, sensitive: bool) -> Self {
        self.sensitive = sensitive;
        self
    }

    /// Returns the declared role.
    pub fn role(&self) -> Option<SemanticRole> {
        self.role
    }

    /// Returns the accessible name.
    pub fn label(&self) -> Option<&str> {
        self.label.as_deref()
    }

    /// Returns the usage hint.
    pub fn hint(&self) -> Option<&str> {
        self.hint.as_deref()
    }

    /// Returns the exposed state.
    pub fn state(&self) -> State {
        self.state
    }

    /// Reports whether the value must be redacted.
    pub fn is_sensitive(&self) -> bool {
        self.sensitive
    }

    /// Derives the actions an element advertises from its bindings.
    pub fn actions(&self, bound: &[Action]) -> Vec<Action> {
        let mut actions = Vec::new();
        for action in bound {
            if self.state.enabled {
                actions.push(*action);
            }
        }
        actions
    }
}
