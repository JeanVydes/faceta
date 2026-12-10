//! Menus: an anchored panel of entries, and the button that opens it.
//!
//! The open state belongs to the application, so a menu is a pure function of
//! `open` plus the entries it was given. Dismissal on an outside press is
//! routed by the presenter, which reports it as a `Dismiss` action.

use faceta_core::identity::NodeKey;
use faceta_core::view::{Action, Interaction, Node, Semantics};
use faceta_layout::{Axis, Dimension, LayoutStyle, Length, Size};
use faceta_style::{Border, TextStyle, Theme, Weight};

use crate::theme::{role, state, text};

/// One selectable row in a menu.
pub struct MenuItem<M> {
    key: NodeKey,
    label: String,
    detail: Option<String>,
    selected: bool,
    message: M,
    interaction: Interaction,
    leading: Option<Node<M>>,
}

impl<M: Clone + 'static> MenuItem<M> {
    /// Creates an entry that emits `message` when chosen.
    pub fn new(key: NodeKey, label: impl Into<String>, message: M) -> Self {
        Self {
            key,
            label: label.into(),
            detail: None,
            selected: false,
            message,
            interaction: Interaction::REST,
            leading: None,
        }
    }

    /// Adds a secondary line under the label.
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// Marks the entry as the current choice.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Reports the interaction the presenter observed for this entry.
    pub fn interaction(mut self, interaction: Interaction) -> Self {
        self.interaction = interaction;
        self
    }

    /// Places a node before the label, such as a selection indicator.
    pub fn leading(mut self, leading: Node<M>) -> Self {
        self.leading = Some(leading);
        self
    }

    /// Builds the node.
    pub fn view(self, theme: &Theme) -> Node<M> {
        let hovered = self.interaction.hovered;
        let background = if self.selected {
            theme.color(faceta_style::ColorToken::Outline)
        } else if hovered {
            theme.color(faceta_style::ColorToken::SurfaceRaised)
        } else {
            theme.color(faceta_style::ColorToken::Surface)
        };
        let foreground = theme.color(faceta_style::ColorToken::OnSurface);
        let label = match &self.detail {
            Some(detail) => format!("{}\n{detail}", self.label),
            None => self.label.clone(),
        };
        let message = self.message.clone();
        let mut node = Node::new(self.key)
            .kind(faceta_core::view::NodeKind::new("menu-item"))
            .layout(
                LayoutStyle::flex(Axis::Horizontal)
                    .size(Size::new(Dimension::Fill, Dimension::Auto))
                    .padding(Length::units(9))
                    .gap(Length::units(10)),
            )
            .interaction(self.interaction)
            .style(
                faceta_style::Style::new()
                    .background(background)
                    .rounded(Length::units(10))
                    .text(text(theme, foreground)),
            )
            .semantics(
                Semantics::new(role("menu-item"), label)
                    .bind(Action::Activate, move || message.clone()),
            );
        let has_leading = self.leading.is_some();
        if let Some(leading) = self.leading {
            node = node.child(leading);
        }
        if has_leading || self.detail.is_some() {
            let label = match self.detail {
                Some(detail) => format!("{}\n{detail}", self.label),
                None => self.label,
            };
            node = node.text(faceta_core::view::RichText::new());
            node = node.child(
                Node::new(NodeKey::from_static("label"))
                    .layout(
                        LayoutStyle::flex(Axis::Vertical)
                            .size(Size::new(Dimension::Fill, Dimension::Auto)),
                    )
                    .style(faceta_style::Style::new().text(text(theme, foreground)))
                    .semantics(Semantics::new(role("label"), label)),
            );
        }
        node
    }
}

/// An anchored menu panel.
pub struct Menu<M> {
    key: NodeKey,
    open: bool,
    width: Length,
    items: Vec<MenuItem<M>>,
}

impl<M: Clone + 'static> Menu<M> {
    /// Creates a menu that is hidden unless `open`.
    pub fn new(key: NodeKey, open: bool) -> Self {
        Self {
            key,
            open,
            width: Length::units(230),
            items: Vec::new(),
        }
    }

    /// Sets the panel width, mirroring CSS `min-width`.
    pub fn width(mut self, width: Length) -> Self {
        self.width = width;
        self
    }

    /// Adds an entry.
    pub fn item(mut self, item: MenuItem<M>) -> Self {
        self.items.push(item);
        self
    }

    /// Builds the node, or `None` when the menu is closed.
    pub fn view(self, theme: &Theme) -> Option<Node<M>> {
        if !self.open {
            return None;
        }
        Some(
            Node::new(self.key)
                .kind(faceta_core::view::NodeKind::new("menu"))
                .layout(
                    LayoutStyle::flex(Axis::Vertical)
                        .size(Size::new(Dimension::Length(self.width), Dimension::Auto))
                        .padding(Length::units(6))
                        .gap(Length::units(2)),
                )
                .style(
                    faceta_style::Style::new()
                        .background(theme.color(faceta_style::ColorToken::SurfaceRaised))
                        .rounded(Length::units(16))
                        .border(Border::all(
                            Length::units(1),
                            theme.color(faceta_style::ColorToken::Outline),
                        ))
                        .shadow(faceta_style::Shadow::soft(
                            Length::units(6),
                            faceta_style::Color::rgba(0, 0, 0, 80),
                        )),
                )
                .semantics(Semantics::new(role("menu"), "Menu"))
                .children(self.items.into_iter().map(|item| item.view(theme))),
        )
    }
}

/// A button that toggles a menu, with a chevron-shaped label.
pub struct MenuButton<M> {
    key: NodeKey,
    label: String,
    open: bool,
    message: M,
    interaction: Interaction,
    size: Option<Size<faceta_layout::Dimension>>,
}

impl<M: Clone + 'static> MenuButton<M> {
    /// Creates the trigger.
    pub fn new(key: NodeKey, label: impl Into<String>, open: bool, message: M) -> Self {
        Self {
            key,
            label: label.into(),
            open,
            message,
            interaction: Interaction::REST,
            size: None,
        }
    }

    /// Reports the interaction the presenter observed for this trigger.
    pub fn interaction(mut self, interaction: Interaction) -> Self {
        self.interaction = interaction;
        self
    }

    /// Fixes the trigger size instead of sizing it from its label.
    pub fn size(mut self, size: Size<faceta_layout::Dimension>) -> Self {
        self.size = Some(size);
        self
    }

    /// Builds the node.
    pub fn view(self, theme: &Theme) -> Node<M> {
        let state = state(self.interaction, false);
        let foreground = theme.color(faceta_style::ColorToken::OnSurface);
        let background = if self.open || state.hovered {
            theme.color(faceta_style::ColorToken::SurfaceRaised)
        } else {
            theme.color(faceta_style::ColorToken::Surface)
        };
        let message = self.message.clone();
        let size = self
            .size
            .unwrap_or_else(|| Size::new(Dimension::Auto, Dimension::Auto));
        Node::new(self.key)
            .kind(faceta_core::view::NodeKind::new("menu-button"))
            .layout(
                LayoutStyle::flex(Axis::Horizontal)
                    .size(size)
                    .padding_sides(faceta_style::Insets::new(
                        Length::units(7),
                        Length::units(31),
                        Length::units(7),
                        Length::units(12),
                    )),
            )
            .interaction(self.interaction)
            .style(
                faceta_style::Style::new()
                    .background(background)
                    .rounded(Length::units(12))
                    .text(
                        TextStyle::new()
                            .size(Length::units(17))
                            .wrap(faceta_style::Wrap::None)
                            .weight(Weight::Bold)
                            .color(foreground),
                    ),
            )
            .semantics(
                Semantics::new(role("menu-button"), self.label)
                    .bind(Action::Activate, move || message.clone()),
            )
    }
}
