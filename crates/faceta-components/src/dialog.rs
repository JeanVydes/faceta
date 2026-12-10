//! Dialogs: a modal surface that traps focus until dismissed.
//!
//! The component draws the scrim, the panel, the title, and the action row; the
//! application decides whether the dialog is open and what each action does.
//! `faceta-desktop`'s overlay routing owns focus trapping, so the dialog only
//! declares the structure it needs.

use faceta_core::identity::NodeKey;
use faceta_core::view::{Action, Node, Semantics};
use faceta_layout::{Align, Axis, Dimension, LayoutStyle, Length, Size};
use faceta_style::{Border, Color, TextStyle, Theme, Weight};

use crate::action::Button;
use crate::theme::{role, text};

/// How wide a dialog panel may be.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Width {
    /// Narrow, for confirmations.
    Small,
    /// The default, for forms.
    #[default]
    Medium,
    /// Wide, for content such as a preview.
    Large,
}

impl Width {
    /// The panel width in logical units.
    pub const fn units(self) -> u16 {
        match self {
            Self::Small => 320,
            Self::Medium => 440,
            Self::Large => 640,
        }
    }
}

/// A modal dialog with a title, body, and actions.
pub struct Dialog<M> {
    key: NodeKey,
    title: String,
    width: Width,
    body: Option<Node<M>>,
    actions: Vec<Node<M>>,
    message: Option<M>,
}

impl<M: Clone + 'static> Dialog<M> {
    /// Creates a dialog with a title.
    pub fn new(key: NodeKey, title: impl Into<String>) -> Self {
        Self {
            key,
            title: title.into(),
            width: Width::Medium,
            body: None,
            actions: Vec::new(),
            message: None,
        }
    }

    /// Sets the panel width.
    pub fn width(mut self, width: Width) -> Self {
        self.width = width;
        self
    }

    /// Adds content under the title.
    pub fn body(mut self, body: Node<M>) -> Self {
        self.body = Some(body);
        self
    }

    /// Adds an action to the footer.
    pub fn action(mut self, action: Node<M>) -> Self {
        self.actions.push(action);
        self
    }

    /// Makes the scrim and the dismiss action emit `message`.
    pub fn dismiss(mut self, message: M) -> Self {
        self.message = Some(message);
        self
    }

    /// Builds the modal subtree: a scrim and a centered panel.
    pub fn view(self, theme: &Theme) -> Vec<Node<M>> {
        let foreground = theme.color(faceta_style::ColorToken::OnSurface);
        let mut panel = Node::new(self.key.clone())
            .kind(faceta_core::view::NodeKind::new("dialog"))
            .layout(
                LayoutStyle::flex(Axis::Vertical)
                    .size(Size::new(
                        Dimension::Length(Length::units(self.width.units())),
                        Dimension::Auto,
                    ))
                    .padding(Length::units(20))
                    .gap(Length::units(14))
                    .align_self(Align::Center),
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
                        Length::units(24),
                        Color::rgba(0, 0, 0, 100),
                    )),
            )
            .child(
                Node::new(NodeKey::from_static("title"))
                    .layout(
                        LayoutStyle::flex(Axis::Horizontal)
                            .size(Size::new(Dimension::Fill, Dimension::Auto)),
                    )
                    .style(
                        faceta_style::Style::new().text(
                            TextStyle::new()
                                .size(Length::units(18))
                                .weight(Weight::Bold)
                                .color(foreground),
                        ),
                    )
                    .semantics(Semantics::new(role("dialog-title"), self.title.clone())),
            );
        if let Some(body) = self.body {
            panel = panel.child(body);
        }
        // The dialog role belongs to the panel, not to the scrim: the scrim is
        // presentation only, while the panel is what an assistive technology
        // should announce.
        panel = panel.semantics(match self.message {
            Some(message) => Semantics::new(role("dialog"), self.title.clone())
                .bind(Action::Dismiss, move || message.clone()),
            None => Semantics::new(role("dialog"), self.title.clone()),
        });
        if !self.actions.is_empty() {
            panel = panel.child(
                Node::new(NodeKey::from_static("actions"))
                    .layout(
                        LayoutStyle::flex(Axis::Horizontal)
                            .size(Size::new(Dimension::Fill, Dimension::Auto))
                            .gap(Length::units(8))
                            .align_self(Align::End),
                    )
                    .children(self.actions),
            );
        }
        let scrim = Node::new(NodeKey::from_static("scrim"))
            .kind(faceta_core::view::NodeKind::new("scrim"))
            .layout(
                LayoutStyle::flex(Axis::Vertical)
                    .size(Size::new(Dimension::Fill, Dimension::Fill))
                    .padding(Length::units(24))
                    .align_self(Align::Center),
            )
            .style(faceta_style::Style::new().background(Color::rgba(0, 0, 0, 140)))
            .child(panel);
        vec![scrim]
    }
}

/// A confirmation dialog with a message and two actions.
pub fn confirm<M: Clone + 'static>(
    key: NodeKey,
    theme: &Theme,
    title: &str,
    accept: (&str, M),
    cancel: (&str, M),
) -> Vec<Node<M>> {
    let (accept_label, accept_message) = accept;
    let (cancel_label, cancel_message) = cancel;
    let dismiss = cancel_message.clone();
    Dialog::new(key, title)
        .width(Width::Small)
        .dismiss(dismiss)
        .action(
            Button::new(NodeKey::from_static("cancel"), cancel_label, cancel_message)
                .variant(crate::action::Variant::Secondary)
                .view(theme),
        )
        .action(
            Button::new(NodeKey::from_static("accept"), accept_label, accept_message).view(theme),
        )
        .view(theme)
}

/// A muted caption style for dialog footers.
pub fn caption(theme: &Theme) -> TextStyle {
    text(theme, theme.color(faceta_style::ColorToken::OnSurfaceMuted)).size(Length::units(12))
}
