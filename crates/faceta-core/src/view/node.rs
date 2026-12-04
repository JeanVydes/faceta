//! Portable nodes composed by applications and component libraries.

use faceta_layout::LayoutStyle;
use faceta_style::Style;

use crate::identity::{NodeId, NodeKey, SemanticPath};

use super::{Action, ActionError, Dirty, NodeKind, NodeSnapshot, Semantics};

/// A declarative node with layout, optional appearance, semantics and children.
///
/// A node is the only visual primitive Faceta provides. Applications compose
/// their own pieces, from a panel to a button, out of nodes, layout, and
/// semantics; the framework ships no built-in widgets.
///
/// Keys are local to the parent. Reusing the same component beneath a different
/// parent creates a different semantic path and retained identity.
pub struct Node<M> {
    pub(crate) key: NodeKey,
    pub(crate) kind: NodeKind,
    pub(crate) properties: Properties<M>,
    pub(crate) children: Vec<Self>,
}

pub(crate) struct Properties<M> {
    pub(crate) layout: LayoutStyle,
    pub(crate) style: Style,
    pub(crate) semantics: Option<Semantics<M>>,
}

impl<M> Node<M> {
    /// Creates an empty structural node with the default layout and appearance.
    pub fn new(key: NodeKey) -> Self {
        Self {
            key,
            kind: NodeKind::default(),
            properties: Properties {
                layout: LayoutStyle::default(),
                style: Style::new(),
                semantics: None,
            },
            children: Vec::new(),
        }
    }

    /// Sets the component kind used to decide retained compatibility.
    pub fn kind(mut self, kind: NodeKind) -> Self {
        self.kind = kind;
        self
    }

    /// Sets how the node and its children are placed.
    pub fn layout(mut self, layout: LayoutStyle) -> Self {
        self.properties.layout = layout;
        self
    }

    /// Sets how the node is painted.
    pub fn style(mut self, style: Style) -> Self {
        self.properties.style = style;
        self
    }

    /// Attaches an accessible description and optional action bindings.
    pub fn semantics(mut self, semantics: Semantics<M>) -> Self {
        self.properties.semantics = Some(semantics);
        self
    }

    /// Appends a child to the node.
    pub fn child(mut self, child: Self) -> Self {
        self.children.push(child);
        self
    }

    /// Changes the message type of this node and its whole subtree.
    ///
    /// This is how a component with its own message type composes into a
    /// parent: every action binding is wrapped with `map`.
    pub fn map_message<N, F>(self, map: F) -> Node<N>
    where
        F: Fn(M) -> N + Clone + 'static,
        M: 'static,
    {
        Node {
            key: self.key,
            kind: self.kind,
            properties: Properties {
                layout: self.properties.layout,
                style: self.properties.style,
                semantics: self
                    .properties
                    .semantics
                    .map(|semantics| semantics.map_message(map.clone())),
            },
            children: self
                .children
                .into_iter()
                .map(|child| child.map_message(map.clone()))
                .collect(),
        }
    }

    /// Returns how many direct children the node has.
    pub fn child_count(&self) -> usize {
        self.children.len()
    }

    /// Appends children in iteration order.
    pub fn children(mut self, children: impl IntoIterator<Item = Self>) -> Self {
        self.children.extend(children);
        self
    }
}

impl<M> Properties<M> {
    pub(crate) fn semantic_snapshot(&self) -> Option<super::SemanticSnapshot> {
        self.semantics.as_ref().map(Semantics::snapshot)
    }

    pub(crate) fn message(&self, action: Action) -> Result<M, ActionError> {
        self.semantics
            .as_ref()
            .ok_or(ActionError::Unsupported)?
            .message(action)
    }

    pub(crate) fn snapshot(
        &self,
        id: NodeId,
        parent: Option<NodeId>,
        path: SemanticPath,
        dirty: Dirty,
    ) -> NodeSnapshot {
        NodeSnapshot::new(
            id,
            parent,
            path,
            self.layout.clone(),
            self.style.clone(),
            self.semantics.as_ref().map(Semantics::snapshot),
            dirty,
        )
    }
}
