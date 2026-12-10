//! Semantic metadata and bindings independent of layout.

use std::sync::Arc;

use crate::runtime::Payload;

use super::{Action, ActionError, REDACTED, SemanticRole, SemanticSnapshot};

/// One bound action and the message factory it produces.
struct Binding<M> {
    action: Action,
    message: Box<dyn Fn(&Payload) -> M>,
}

/// Optional accessible metadata and action bindings for a view node.
///
/// A node may bind any action in the closed [`Action`] vocabulary. Bindings
/// are kept in declaration order, so an advertised action list is stable.
pub struct Semantics<M> {
    role: SemanticRole,
    name: Arc<str>,
    enabled: bool,
    sensitive: bool,
    bindings: Vec<Binding<M>>,
}

impl<M> Semantics<M> {
    /// Creates an enabled semantic description with no action bindings.
    pub fn new(role: SemanticRole, name: impl Into<Arc<str>>) -> Self {
        Self {
            role,
            name: name.into(),
            enabled: true,
            sensitive: false,
            bindings: Vec::new(),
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
    /// Binding the same action again replaces its factory and keeps its
    /// original position.
    pub fn bind(self, action: Action, message: impl Fn() -> M + 'static) -> Self {
        self.bind_payload(action, move |_| message())
    }

    /// Associates an action with a message factory that receives its payload.
    pub fn bind_payload(
        mut self,
        action: Action,
        message: impl Fn(&Payload) -> M + 'static,
    ) -> Self {
        let binding = Binding {
            action,
            message: Box::new(message),
        };
        match self
            .bindings
            .iter_mut()
            .find(|existing| existing.action == action)
        {
            Some(existing) => existing.message = binding.message,
            None => self.bindings.push(binding),
        }
        self
    }

    /// Rebuilds the bindings with a different message type.
    ///
    /// Each factory is wrapped so the parent sees the mapped message, which
    /// lets a child component with its own message type compose into a
    /// parent's tree.
    pub(super) fn map_message<N, F>(self, map: F) -> Semantics<N>
    where
        F: Fn(M) -> N + Clone + 'static,
        M: 'static,
    {
        Semantics {
            role: self.role,
            name: self.name,
            enabled: self.enabled,
            sensitive: self.sensitive,
            bindings: self
                .bindings
                .into_iter()
                .map(|binding| {
                    let map = map.clone();
                    let message = binding.message;
                    Binding {
                        action: binding.action,
                        message: Box::new(move |payload| map(message(payload))),
                    }
                })
                .collect(),
        }
    }

    pub(super) fn snapshot(&self) -> SemanticSnapshot {
        let actions: Vec<Action> = self
            .bindings
            .iter()
            .filter(|_| self.enabled)
            .map(|binding| binding.action)
            .collect();
        let name: Arc<str> = if self.sensitive {
            REDACTED.into()
        } else {
            self.name.clone()
        };
        SemanticSnapshot::new(
            self.role,
            name,
            self.enabled,
            actions.into(),
            self.sensitive,
        )
    }

    pub(super) fn message(&self, action: Action, payload: &Payload) -> Result<M, ActionError> {
        self.binding(action)
            .map(|binding| (binding.message)(payload))
    }

    fn binding(&self, action: Action) -> Result<&Binding<M>, ActionError> {
        let binding = self
            .bindings
            .iter()
            .find(|binding| binding.action == action)
            .ok_or(ActionError::Unsupported)?;
        if self.enabled {
            Ok(binding)
        } else {
            Err(ActionError::Disabled)
        }
    }
}
