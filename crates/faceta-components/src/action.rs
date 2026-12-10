//! Buttons: the primary action control.
//!
//! A button owns no state. The application passes its label, optional icon,
//! enabled flag, and the interaction the presenter observed, and the component
//! returns one node with a bound action and an accessible role.

use faceta_core::identity::NodeKey;
use faceta_core::view::{Action, Interaction, Node, Semantics};
use faceta_layout::{Align, Axis, Dimension, LayoutStyle, Length, Size};
use faceta_style::{Theme, Weight};

use crate::theme::{self, role, state, text};

/// How prominent a button is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Variant {
    /// Accent fill, for the main action of a surface.
    #[default]
    Primary,
    /// Neutral fill, for secondary actions.
    Secondary,
    /// No fill until hovered, for icon-sized or inline actions.
    Ghost,
}

/// A text button with an optional leading icon.
pub struct Button<M> {
    key: NodeKey,
    label: String,
    message: M,
    variant: Variant,
    icon: Option<Node<M>>,
    disabled: bool,
    interaction: Interaction,
}

impl<M: Clone + 'static> Button<M> {
    /// Creates a button that emits `message` when activated.
    pub fn new(key: NodeKey, label: impl Into<String>, message: M) -> Self {
        Self {
            key,
            label: label.into(),
            message,
            variant: Variant::Primary,
            icon: None,
            disabled: false,
            interaction: Interaction::REST,
        }
    }

    /// Sets how prominent the button is.
    pub fn variant(mut self, variant: Variant) -> Self {
        self.variant = variant;
        self
    }

    /// Places a node, usually an icon, before the label.
    pub fn icon(mut self, icon: Node<M>) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Marks the button as rejecting interaction.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Reports the interaction the presenter observed for this button.
    pub fn interaction(mut self, interaction: Interaction) -> Self {
        self.interaction = interaction;
        self
    }

    /// Builds the node.
    pub fn view(self, theme: &Theme) -> Node<M> {
        let state = state(self.interaction, self.disabled);
        let foreground = if self.variant == Variant::Primary {
            theme.color(faceta_style::ColorToken::OnAccent)
        } else {
            theme.color(faceta_style::ColorToken::OnSurface)
        };
        let mut style = theme::filled(theme, state, self.variant == Variant::Primary);
        if self.variant == Variant::Ghost && !state.hovered {
            style.background = None;
        }
        style.text = Some(text(theme, foreground).weight(Weight::Medium));

        let message = self.message.clone();
        let mut node = Node::new(self.key)
            .kind(faceta_core::view::NodeKind::new("button"))
            .layout(
                LayoutStyle::flex(Axis::Horizontal)
                    .size(Size::new(Dimension::Auto, Dimension::Auto))
                    .padding_sides(faceta_style::Insets::new(
                        theme.spacing().height,
                        Length::units(16),
                        theme.spacing().height,
                        Length::units(16),
                    ))
                    .gap(theme.spacing().width)
                    .align_self(Align::Start),
            )
            .interaction(self.interaction)
            .style(style)
            .semantics(
                Semantics::new(role("button"), self.label.clone())
                    .enabled(!self.disabled)
                    .bind(Action::Activate, move || message.clone()),
            );
        if let Some(icon) = self.icon {
            node = node.child(icon);
        }
        node
    }
}

/// A square button that shows only an icon.
pub struct IconButton<M> {
    key: NodeKey,
    label: String,
    message: M,
    icon: Option<Node<M>>,
    size: Length,
    disabled: bool,
    interaction: Interaction,
}

impl<M: Clone + 'static> IconButton<M> {
    /// Creates an icon button with an accessible label.
    ///
    /// The icon is optional: a presenter that draws the glyph itself can use
    /// the button only for its hit area, name, and action.
    pub fn new(key: NodeKey, label: impl Into<String>, message: M) -> Self {
        Self {
            key,
            label: label.into(),
            message,
            icon: None,
            size: Length::units(36),
            disabled: false,
            interaction: Interaction::REST,
        }
    }

    /// Places a node, usually an icon, inside the button.
    pub fn icon(mut self, icon: Node<M>) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Sets the square side length.
    pub fn size(mut self, size: Length) -> Self {
        self.size = size;
        self
    }

    /// Marks the button as rejecting interaction.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Reports the interaction the presenter observed for this button.
    pub fn interaction(mut self, interaction: Interaction) -> Self {
        self.interaction = interaction;
        self
    }

    /// Builds the node.
    pub fn view(self, theme: &Theme) -> Node<M> {
        let state = state(self.interaction, self.disabled);
        let mut style = theme::filled(theme, state, false);
        if !state.hovered && !state.pressed {
            style.background = None;
        }
        let message = self.message.clone();
        let mut node = Node::new(self.key)
            .kind(faceta_core::view::NodeKind::new("icon-button"))
            .text(faceta_core::view::RichText::new())
            .layout(
                LayoutStyle::flex(Axis::Horizontal)
                    .size(Size::new(
                        Dimension::Length(self.size),
                        Dimension::Length(self.size),
                    ))
                    .shrink(0),
            )
            .interaction(self.interaction)
            .style(style.rounded(theme::radius(theme)))
            .semantics(
                Semantics::new(role("icon-button"), self.label)
                    .enabled(!self.disabled)
                    .bind(Action::Activate, move || message.clone()),
            );
        if let Some(icon) = self.icon {
            node = node.child(icon);
        }
        node
    }
}
