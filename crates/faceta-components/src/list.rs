//! Lists, sidebar rows, and tabs.
//!
//! These are selection surfaces: the application owns which entry is current
//! and what each one does, and the component only renders that decision.

use faceta_core::identity::NodeKey;
use faceta_core::view::{Action, Interaction, Node, Semantics};
use faceta_layout::{Axis, Dimension, LayoutStyle, Length, Size};
use faceta_style::{ColorToken, Theme, Wrap};

use crate::theme::{role, text};

/// One row in a list or sidebar.
pub struct ListItem<M> {
    key: NodeKey,
    label: String,
    selected: bool,
    message: M,
    interaction: Interaction,
    trailing: Option<Node<M>>,
}

impl<M: Clone + 'static> ListItem<M> {
    /// Creates a selectable row.
    pub fn new(key: NodeKey, label: impl Into<String>, message: M) -> Self {
        Self {
            key,
            label: label.into(),
            selected: false,
            message,
            interaction: Interaction::REST,
            trailing: None,
        }
    }

    /// Marks the row as the current entry.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Reports the interaction the presenter observed for this row.
    pub fn interaction(mut self, interaction: Interaction) -> Self {
        self.interaction = interaction;
        self
    }

    /// Adds a node at the trailing edge, such as a delete button.
    pub fn trailing(mut self, trailing: Node<M>) -> Self {
        self.trailing = Some(trailing);
        self
    }

    /// Builds the node.
    pub fn view(self, theme: &Theme) -> Node<M> {
        let active = self.selected || self.interaction.hovered;
        let background = if active {
            theme.color(ColorToken::SurfaceRaised)
        } else {
            theme.color(ColorToken::Surface)
        };
        let foreground = theme.color(ColorToken::OnSurface);
        let message = self.message.clone();
        let mut node = Node::new(self.key)
            .kind(faceta_core::view::NodeKind::new("list-item"))
            .layout(
                LayoutStyle::flex(Axis::Horizontal)
                    .size(Size::new(Dimension::Fill, Dimension::Auto))
                    .padding_sides(faceta_style::Insets::new(
                        Length::units(8),
                        Length::units(12),
                        Length::units(8),
                        Length::units(12),
                    ))
                    .gap(Length::units(6)),
            )
            .interaction(self.interaction)
            .style(
                faceta_style::Style::new()
                    .background(background)
                    .rounded(Length::units(10))
                    .text(
                        text(theme, foreground)
                            .wrap(Wrap::None)
                            .overflow(faceta_style::TextOverflow::Ellipsis),
                    ),
            )
            .semantics(
                Semantics::new(role("list-item"), self.label)
                    .bind(Action::Activate, move || message.clone()),
            );
        if let Some(trailing) = self.trailing {
            node = node.child(trailing);
        }
        node
    }
}

/// A vertical list with an optional group heading.
pub struct List<M> {
    key: NodeKey,
    heading: Option<String>,
    items: Vec<ListItem<M>>,
    scroll: bool,
}

impl<M: Clone + 'static> List<M> {
    /// Creates an empty list.
    pub fn new(key: NodeKey) -> Self {
        Self {
            key,
            heading: None,
            items: Vec::new(),
            scroll: false,
        }
    }

    /// Adds a heading above the entries, like `.grp`.
    pub fn heading(mut self, heading: impl Into<String>) -> Self {
        self.heading = Some(heading.into());
        self
    }

    /// Lets the list take the remaining height and clip its content.
    pub fn scroll(mut self, scroll: bool) -> Self {
        self.scroll = scroll;
        self
    }

    /// Adds an entry.
    pub fn item(mut self, item: ListItem<M>) -> Self {
        self.items.push(item);
        self
    }

    /// Builds the node.
    pub fn view(self, theme: &Theme) -> Node<M> {
        let mut node = Node::new(self.key)
            .kind(faceta_core::view::NodeKind::new("list"))
            .layout(LayoutStyle::flex(Axis::Vertical).size(Size::new(
                Dimension::Fill,
                if self.scroll {
                    Dimension::Fill
                } else {
                    Dimension::Auto
                },
            )))
            .style(faceta_style::Style::new());
        if self.scroll {
            // A scrolling list clips its content to its own box.
            node = node.layout(
                LayoutStyle::flex(Axis::Vertical)
                    .size(Size::new(Dimension::Fill, Dimension::Fill))
                    .grow(1),
            );
            node = node.style(faceta_style::Style::new().overflow_hidden());
        }
        if let Some(heading) = self.heading {
            node = node.child(
                Node::new(NodeKey::from_static("heading"))
                    .layout(
                        LayoutStyle::flex(Axis::Horizontal)
                            .size(Size::new(Dimension::Fill, Dimension::Auto))
                            .padding_sides(faceta_style::Insets::new(
                                Length::units(12),
                                Length::units(12),
                                Length::units(6),
                                Length::units(12),
                            )),
                    )
                    .style(
                        faceta_style::Style::new()
                            .text(text(theme, theme.color(ColorToken::OnSurfaceMuted))),
                    )
                    .semantics(Semantics::new(role("list-heading"), heading)),
            );
        }
        node.children(self.items.into_iter().map(|item| item.view(theme)))
    }
}

/// One tab in a tab bar.
pub struct Tab<M> {
    key: NodeKey,
    label: String,
    selected: bool,
    message: M,
}

impl<M: Clone + 'static> Tab<M> {
    /// Creates a tab.
    pub fn new(key: NodeKey, label: impl Into<String>, selected: bool, message: M) -> Self {
        Self {
            key,
            label: label.into(),
            selected,
            message,
        }
    }

    /// Builds the node.
    pub fn view(self, theme: &Theme) -> Node<M> {
        let foreground = theme.color(if self.selected {
            ColorToken::OnSurface
        } else {
            ColorToken::OnSurfaceMuted
        });
        let mut style = faceta_style::Style::new()
            .rounded(theme.radius().left)
            .text(text(theme, foreground));
        if self.selected {
            style = style.background(theme.color(ColorToken::SurfaceRaised));
        }
        let message = self.message.clone();
        Node::new(self.key)
            .kind(faceta_core::view::NodeKind::new("tab"))
            .layout(
                LayoutStyle::flex(Axis::Horizontal).padding_sides(faceta_style::Insets::new(
                    Length::units(8),
                    Length::units(12),
                    Length::units(8),
                    Length::units(12),
                )),
            )
            .style(style)
            .semantics(
                Semantics::new(role("tab"), self.label)
                    .bind(Action::Activate, move || message.clone()),
            )
    }
}

/// A horizontal tab bar.
pub struct Tabs<M> {
    key: NodeKey,
    tabs: Vec<Tab<M>>,
}

impl<M: Clone + 'static> Tabs<M> {
    /// Creates an empty tab bar.
    pub fn new(key: NodeKey) -> Self {
        Self {
            key,
            tabs: Vec::new(),
        }
    }

    /// Adds a tab.
    pub fn tab(mut self, tab: Tab<M>) -> Self {
        self.tabs.push(tab);
        self
    }

    /// Builds the node.
    pub fn view(self, theme: &Theme) -> Node<M> {
        Node::new(self.key)
            .kind(faceta_core::view::NodeKind::new("tabs"))
            .layout(
                LayoutStyle::flex(Axis::Horizontal)
                    .size(Size::new(Dimension::Fill, Dimension::Auto))
                    .gap(Length::units(2)),
            )
            .style(faceta_style::Style::new())
            .children(self.tabs.into_iter().map(|tab| tab.view(theme)))
    }
}
