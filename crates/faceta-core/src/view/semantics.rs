//! Semantic metadata and bindings independent of layout.

use std::sync::Arc;

use super::{Action, ActionError, REDACTED, SemanticRole, SemanticSnapshot};

/// Optional accessible metadata and action bindings for a view node.
pub struct Semantics<M> {
    role: SemanticRole,
    name: Arc<str>,
    enabled: bool,
    sensitive: bool,
    activation: Option<Box<dyn Fn() -> M>>,
}

impl<M> Semantics<M> {
    /// Creates an enabled semantic description with no action bindings.
    pub fn new(role: SemanticRole, name: impl Into<Arc<str>>) -> Self {
        Self {
            role,
            name: name.into(),
            enabled: true,
            sensitive: false,
            activation: None,
        }
    }

    /// Sets availability for the node's bound actions.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Marks the accessible name as sensitive.
    ///
    /// A sensitive name is replaced by a redaction marker in snapshots, so it
    /// never reaches diagnostics, traces, or a presenter by default.
    pub fn sensitive(mut self, sensitive: bool) -> Self {
        self.sensitive = sensitive;
        self
    }

    /// Associates an action with a message factory.
    ///
    /// Binding the same action again replaces its factory.
    pub fn bind(mut self, action: Action, message: impl Fn() -> M + 'static) -> Self {
        match action {
            Action::Activate => self.activation = Some(Box::new(message)),
        }
        self
    }

    pub(super) fn snapshot(&self) -> SemanticSnapshot {
        let actions: &'static [Action] = if self.binding(Action::Activate).is_ok() {
            &[Action::Activate]
        } else {
            &[]
        };
        let name: Arc<str> = if self.sensitive {
            REDACTED.into()
        } else {
            self.name.clone()
        };
        SemanticSnapshot::new(self.role, name, self.enabled, actions, self.sensitive)
    }

    pub(super) fn message(&self, action: Action) -> Result<M, ActionError> {
        self.binding(action).map(|binding| binding())
    }

    fn binding(&self, action: Action) -> Result<&dyn Fn() -> M, ActionError> {
        let binding = match action {
            Action::Activate => self.activation.as_deref(),
        }
        .ok_or(ActionError::Unsupported)?;
        if self.enabled {
            Ok(binding)
        } else {
            Err(ActionError::Disabled)
        }
    }
}
