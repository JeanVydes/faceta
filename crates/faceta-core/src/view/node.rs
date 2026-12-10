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
///
/// Nodes are cheap to clone: children are copied structurally and the action
/// factories inside semantics are shared. A memoized view returns a clone of
/// the subtree it retained, which behaves exactly like rebuilding it, so the
/// clone is available for every message type.
pub struct Node<M> {
    pub(crate) key: NodeKey,
    pub(crate) kind: NodeKind,
    pub(crate) properties: Properties<M>,
    pub(crate) children: Vec<Self>,
}

impl<M> Clone for Node<M> {
    fn clone(&self) -> Self {
        Self {
            key: self.key.clone(),
            kind: self.kind,
            properties: self.properties.clone(),
            children: self.children.clone(),
        }
    }
}

pub(crate) struct Properties<M> {
    pub(crate) layout: LayoutStyle,
    pub(crate) style: Style,
    pub(crate) content: Option<super::RichText>,
    pub(crate) caret: Option<usize>,
    pub(crate) interaction: super::Interaction,
    pub(crate) semantics: Option<Semantics<M>>,
}

impl<M> Clone for Properties<M> {
    fn clone(&self) -> Self {
        Self {
            layout: self.layout.clone(),
            style: self.style.clone(),
            content: self.content.clone(),
            caret: self.caret,
            interaction: self.interaction,
            semantics: self.semantics.clone(),
        }
    }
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
                content: None,
                caret: None,
                interaction: super::Interaction::REST,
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

    /// Declares the observed interaction state.
    ///
    /// A presenter reports hover, focus, and press here, so styling can react
    /// to them without the application binding an action per state.
    pub fn interaction(mut self, interaction: super::Interaction) -> Self {
        self.properties.interaction = interaction;
        self
    }

    /// Sets rich text content with per-span styles.
    ///
    /// The text is laid out as one box, so a paragraph keeps its wrapping
    /// while individual words carry their own style.
    pub fn text(mut self, text: super::RichText) -> Self {
        self.properties.content = Some(text);
        self
    }

    /// Sets the caret byte offset in displayed text when this node has focus.
    pub fn text_caret(mut self, offset: usize) -> Self {
        self.properties.caret = Some(offset);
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
                content: self.properties.content,
                caret: self.properties.caret,
                interaction: self.properties.interaction,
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

    pub(crate) fn message(
        &self,
        action: Action,
        payload: &crate::runtime::Payload,
    ) -> Result<M, ActionError> {
        self.semantics
            .as_ref()
            .ok_or(ActionError::Unsupported)?
            .message(action, payload)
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
            path,
            super::snapshot::Parts {
                parent,
                interaction: self.interaction,
                layout: self.layout.clone(),
                style: self.style.clone(),
                content: self.content.clone(),
                caret: self.caret,
                semantics: self.semantics.as_ref().map(Semantics::snapshot),
                dirty,
            },
        )
    }
}
