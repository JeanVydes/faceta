//! Logical focus, focus scopes, and pointer capture.
//!
//! Host focus is an independent observation. This module owns only the
//! logical intent: which retained node should be focused, which scope is
//! active, and which node owns the current pointer gesture. A presenter
//! reports the host result separately and never writes logical focus directly.

use std::collections::BTreeSet;

use crate::identity::NodeId;

/// The logical focus state of one runtime.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Focus {
    focused: Option<NodeId>,
    scopes: Vec<Scope>,
    capture: Option<Capture>,
}

/// One active focus scope, innermost last.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scope {
    owner: Option<NodeId>,
    modal: bool,
    members: BTreeSet<NodeId>,
    restore: Option<NodeId>,
}

/// A pointer or keyboard gesture owned by one node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capture {
    owner: NodeId,
    kind: CaptureKind,
}

impl Capture {
    /// Returns the node that owns the gesture.
    pub const fn owner(self) -> NodeId {
        self.owner
    }

    /// Returns the input channel of the gesture.
    pub const fn kind(self) -> CaptureKind {
        self.kind
    }
}

/// The input channel that owns a capture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum CaptureKind {
    /// Pointer press, drag, or release sequence.
    Pointer,
    /// Keyboard gesture such as a held key or a drag-select.
    Keyboard,
}

/// Why a focus or capture request was rejected.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum FocusError {
    /// The node is not a member of any active scope.
    #[error("target {0:?} is outside every active focus scope")]
    OutOfScope(NodeId),
    /// The node handle is stale or belongs to another runtime.
    #[error("target {0:?} is not a live node")]
    StaleTarget(NodeId),
    /// Another node already owns the gesture.
    #[error("capture is already owned by {0:?}")]
    AlreadyCaptured(NodeId),
    /// No gesture is active.
    #[error("no capture is active")]
    NotCaptured,
}

impl Focus {
    /// Creates an empty focus state with a single root scope.
    pub fn new() -> Self {
        Self {
            focused: None,
            scopes: vec![Scope::root()],
            capture: None,
        }
    }

    /// Returns the node that should hold logical focus.
    pub fn focused(&self) -> Option<NodeId> {
        self.focused
    }

    /// Returns the active capture, if any.
    pub fn current_capture(&self) -> Option<Capture> {
        self.capture
    }

    /// Reports whether the innermost active scope is modal.
    pub fn is_modal(&self) -> bool {
        self.scopes.last().is_some_and(|scope| scope.modal)
    }

    /// Moves logical focus to a node inside the active scopes.
    ///
    /// # Errors
    ///
    /// Returns [`FocusError::OutOfScope`] when no active scope contains the
    /// node.
    pub fn focus(&mut self, target: NodeId) -> Result<(), FocusError> {
        if !self.in_scope(target) {
            return Err(FocusError::OutOfScope(target));
        }
        self.focused = Some(target);
        Ok(())
    }

    /// Clears logical focus.
    pub fn blur(&mut self) {
        self.focused = None;
    }

    /// Adds a node to the root scope.
    pub fn admit_root(&mut self, node: NodeId) {
        if let Some(root) = self.scopes.first_mut() {
            root.admit(node);
        }
    }

    /// Opens a modal scope that restricts focus to `members`.
    ///
    /// The previous focus is remembered and restored when the scope closes.
    pub fn push_modal(&mut self, owner: NodeId, members: impl IntoIterator<Item = NodeId>) {
        let scope = Scope {
            owner: Some(owner),
            modal: true,
            members: members.into_iter().collect(),
            restore: self.focused,
        };
        self.scopes.push(scope);
        // A gesture opened before the modal cannot keep receiving input.
        self.capture = None;
        let restore = self.scopes.last().and_then(|scope| scope.restore);
        self.focused = match restore.filter(|target| self.in_scope(*target)) {
            Some(target) => Some(target),
            None => self
                .scopes
                .last()
                .and_then(|scope| scope.members.iter().next().copied()),
        };
    }

    /// Closes the innermost scope and restores eligible focus.
    ///
    /// Returns `false` when only the root scope remains.
    pub fn pop_scope(&mut self) -> bool {
        if self.scopes.len() <= 1 {
            return false;
        }
        let Some(closed) = self.scopes.pop() else {
            return false;
        };
        // A gesture opened inside the closed scope cannot outlive it.
        if self
            .capture
            .is_some_and(|capture| !self.in_scope(capture.owner))
        {
            self.capture = None;
        }
        let restore = closed.restore.filter(|target| self.in_scope(*target));
        self.focused = match restore {
            Some(target) => Some(target),
            None if self.focused.is_some_and(|focused| !self.in_scope(focused)) => None,
            None => self.focused,
        };
        true
    }

    /// Claims the pointer or keyboard gesture for a node.
    ///
    /// # Errors
    ///
    /// Returns [`FocusError::AlreadyCaptured`] when a different node owns the
    /// gesture.
    pub fn begin_capture(&mut self, owner: NodeId, kind: CaptureKind) -> Result<(), FocusError> {
        match self.capture {
            Some(current) if current.owner != owner => {
                Err(FocusError::AlreadyCaptured(current.owner))
            }
            _ => {
                self.capture = Some(Capture { owner, kind });
                Ok(())
            }
        }
    }

    /// Releases the current capture.
    ///
    /// # Errors
    ///
    /// Returns [`FocusError::NotCaptured`] when no gesture is active.
    pub fn release(&mut self) -> Result<Capture, FocusError> {
        self.capture.take().ok_or(FocusError::NotCaptured)
    }

    /// Drops focus and capture that reference a node that is no longer live.
    ///
    /// Call this after reconciliation with the predicate for a live handle.
    pub fn retain_live(&mut self, live: impl Fn(NodeId) -> bool) {
        if self.focused.is_some_and(|focused| !live(focused)) {
            self.focused = None;
        }
        if self.capture.is_some_and(|capture| !live(capture.owner)) {
            self.capture = None;
        }
        for scope in &mut self.scopes {
            scope.members.retain(|member| live(*member));
            scope.restore = scope.restore.filter(|target| live(*target));
        }
    }

    /// Lists the nodes eligible for tab traversal, in scope order.
    pub fn tab_order(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.scopes
            .iter()
            .rev()
            .flat_map(|scope| scope.members.iter().copied())
            .collect::<Vec<_>>()
            .into_iter()
    }

    /// Resolves the next tab stop, wrapping at the end.
    pub fn next_tab(&self, forward: bool) -> Option<NodeId> {
        let order: Vec<_> = self.tab_order().collect();
        if order.is_empty() {
            return None;
        }
        let current = self
            .focused
            .and_then(|focused| order.iter().position(|node| *node == focused));
        let index = match (current, forward) {
            (Some(index), true) => (index + 1) % order.len(),
            (Some(index), false) => (index + order.len() - 1) % order.len(),
            (None, true) => 0,
            (None, false) => order.len() - 1,
        };
        order.get(index).copied()
    }

    fn in_scope(&self, target: NodeId) -> bool {
        // A modal innermost scope restricts focus to its own members.
        match self.scopes.last() {
            Some(scope) if scope.modal => scope.members.contains(&target),
            _ => self
                .scopes
                .iter()
                .any(|scope| scope.members.contains(&target)),
        }
    }
}

impl Scope {
    /// The root scope, which every node joins when registered.
    fn root() -> Self {
        Self {
            owner: None,
            modal: false,
            members: BTreeSet::new(),
            restore: None,
        }
    }

    /// Adds a node to the root scope.
    pub fn admit(&mut self, node: NodeId) {
        self.members.insert(node);
    }
}
