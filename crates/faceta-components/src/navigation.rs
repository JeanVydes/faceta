//! Toolbars and breadcrumbs.
//!
//! Both are containers: they place children along one axis and carry no state.

use faceta_core::identity::NodeKey;
use faceta_core::view::{Action, Node, Semantics};
use faceta_layout::{Align, Axis, Dimension, LayoutStyle, Length, Size};
use faceta_style::{ColorToken, Theme};

use crate::theme::{role, text};

/// A horizontal bar of controls.
pub struct Toolbar<M> {
    key: NodeKey,
    children: Vec<Node<M>>,
}

impl<M: Clone + 'static> Toolbar<M> {
    /// Creates an empty toolbar.
    pub fn new(key: NodeKey) -> Self {
        Self {
            key,
            children: Vec::new(),
        }
    }

    /// Adds a control.
    pub fn child(mut self, child: Node<M>) -> Self {
        self.children.push(child);
        self
    }

    /// Adds children in order.
    pub fn children(mut self, children: impl IntoIterator<Item = Node<M>>) -> Self {
        self.children.extend(children);
        self
    }

    /// Builds the node.
    pub fn view(self) -> Node<M> {
        Node::new(self.key)
            .kind(faceta_core::view::NodeKind::new("toolbar"))
            .layout(
                LayoutStyle::flex(Axis::Horizontal)
                    .size(Size::new(Dimension::Fill, Dimension::Auto))
                    .padding(Length::units(10))
                    .gap(Length::units(6))
                    .align_self(Align::Center),
            )
            .children(self.children)
    }
}

/// One step in a breadcrumb trail.
pub struct Crumb<M> {
    key: NodeKey,
    label: String,
    message: Option<M>,
    current: bool,
}

impl<M: Clone + 'static> Crumb<M> {
    /// Creates a crumb; the last one is usually current.
    pub fn new(key: NodeKey, label: impl Into<String>) -> Self {
        Self {
            key,
            label: label.into(),
            message: None,
            current: false,
        }
    }

    /// Makes the crumb navigate when activated.
    pub fn on_activate(mut self, message: M) -> Self {
        self.message = Some(message);
        self
    }

    /// Marks the crumb as the current location.
    pub fn current(mut self, current: bool) -> Self {
        self.current = current;
        self
    }

    /// Builds the node.
    pub fn view(self, theme: &Theme) -> Node<M> {
        let foreground = theme.color(if self.current {
            ColorToken::OnSurface
        } else {
            ColorToken::OnSurfaceMuted
        });
        let mut semantics = Semantics::new(role("crumb"), self.label);
        if let Some(message) = self.message {
            semantics = semantics.bind(Action::Activate, move || message.clone());
        }
        Node::new(self.key)
            .layout(LayoutStyle::flex(Axis::Horizontal).padding(Length::units(2)))
            .style(
                faceta_style::Style::new()
                    .rounded(Length::units(6))
                    .text(text(theme, foreground)),
            )
            .semantics(semantics)
    }
}

/// A breadcrumb trail separated by slashes.
pub struct Breadcrumb<M> {
    key: NodeKey,
    crumbs: Vec<Crumb<M>>,
}

impl<M: Clone + 'static> Breadcrumb<M> {
    /// Creates an empty trail.
    pub fn new(key: NodeKey) -> Self {
        Self {
            key,
            crumbs: Vec::new(),
        }
    }

    /// Adds a step.
    pub fn crumb(mut self, crumb: Crumb<M>) -> Self {
        self.crumbs.push(crumb);
        self
    }

    /// Builds the node.
    pub fn view(self, theme: &Theme) -> Node<M> {
        let mut children = Vec::new();
        let count = self.crumbs.len();
        for (index, crumb) in self.crumbs.into_iter().enumerate() {
            children.push(crumb.view(theme));
            if index + 1 < count {
                children.push(
                    Node::new(NodeKey::from_static("separator"))
                        .layout(LayoutStyle::flex(Axis::Horizontal))
                        .style(
                            faceta_style::Style::new()
                                .text(text(theme, theme.color(ColorToken::OnSurfaceMuted))),
                        )
                        .semantics(Semantics::new(role("crumb-separator"), "/")),
                );
            }
        }
        Node::new(self.key)
            .kind(faceta_core::view::NodeKind::new("breadcrumb"))
            .layout(
                LayoutStyle::flex(Axis::Horizontal)
                    .size(Size::new(Dimension::Fill, Dimension::Auto))
                    .gap(Length::units(4))
                    .align_self(Align::Center),
            )
            .children(children)
    }
}
