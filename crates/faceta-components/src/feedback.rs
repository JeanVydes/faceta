//! Feedback: transient notices and persistent banners.
//!
//! A toast disappears on a timer the application schedules, and a banner stays
//! until its state changes. Neither owns a clock.

use faceta_core::identity::NodeKey;
use faceta_core::view::{Action, Node, Semantics};
use faceta_layout::{Align, Axis, Dimension, LayoutStyle, Length, Size};
use faceta_style::{ColorToken, Theme};

use crate::theme::{role, text};

/// How important a notice is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    /// Neutral information.
    #[default]
    Info,
    /// Something succeeded.
    Success,
    /// Something needs attention.
    Warning,
    /// Something failed.
    Danger,
}

impl Tone {
    /// The color token this tone resolves to.
    pub const fn token(self) -> ColorToken {
        match self {
            Self::Info => ColorToken::OnSurface,
            Self::Success => ColorToken::Accent,
            Self::Warning => ColorToken::Outline,
            Self::Danger => ColorToken::Danger,
        }
    }
}

/// A short message that floats over the content.
pub struct Toast<M> {
    key: NodeKey,
    message: String,
    tone: Tone,
    dismiss: Option<M>,
}

impl<M: Clone + 'static> Toast<M> {
    /// Creates a toast.
    pub fn new(key: NodeKey, message: impl Into<String>) -> Self {
        Self {
            key,
            message: message.into(),
            tone: Tone::Info,
            dismiss: None,
        }
    }

    /// Sets the tone.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Makes the toast dismissable, emitting `message`.
    pub fn dismiss(mut self, message: M) -> Self {
        self.dismiss = Some(message);
        self
    }

    /// Builds the node.
    pub fn view(self, theme: &Theme) -> Node<M> {
        let mut semantics = Semantics::new(role("toast"), self.message.clone());
        if let Some(message) = self.dismiss {
            semantics = semantics.bind(Action::Dismiss, move || message.clone());
        }
        Node::new(self.key)
            .layout(
                LayoutStyle::flex(Axis::Horizontal)
                    .size(Size::new(Dimension::Auto, Dimension::Auto))
                    .min_size(Size::new(
                        Dimension::Length(Length::units(180)),
                        Dimension::Auto,
                    ))
                    .padding_sides(faceta_style::Insets::new(
                        Length::units(8),
                        Length::units(16),
                        Length::units(8),
                        Length::units(16),
                    ))
                    .align_self(Align::Center),
            )
            .style(
                faceta_style::Style::new()
                    .background(theme.color(ColorToken::OnSurface))
                    .rounded(Length::units(20))
                    .text(text(theme, theme.color(ColorToken::Surface)))
                    .border(faceta_style::Border::all(
                        Length::units(1),
                        theme.color(self.tone.token()),
                    )),
            )
            .semantics(semantics)
    }
}

/// A message pinned inside the layout.
pub struct Banner<M> {
    key: NodeKey,
    message: String,
    tone: Tone,
    action: Option<Node<M>>,
}

impl<M: Clone + 'static> Banner<M> {
    /// Creates a banner.
    pub fn new(key: NodeKey, message: impl Into<String>) -> Self {
        Self {
            key,
            message: message.into(),
            tone: Tone::Info,
            action: None,
        }
    }

    /// Sets the tone.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Adds a trailing action.
    pub fn action(mut self, action: Node<M>) -> Self {
        self.action = Some(action);
        self
    }

    /// Builds the node.
    pub fn view(self, theme: &Theme) -> Node<M> {
        let mut node = Node::new(self.key)
            .layout(
                LayoutStyle::flex(Axis::Horizontal)
                    .size(Size::new(Dimension::Fill, Dimension::Auto))
                    .padding_sides(faceta_style::Insets::new(
                        Length::units(10),
                        Length::units(14),
                        Length::units(10),
                        Length::units(14),
                    ))
                    .gap(Length::units(10))
                    .align_self(Align::Center),
            )
            .style(
                faceta_style::Style::new()
                    .background(theme.color(ColorToken::SurfaceRaised))
                    .rounded(theme.radius().left)
                    .text(text(theme, theme.color(ColorToken::OnSurface)))
                    .border(faceta_style::Border::all(
                        Length::units(1),
                        theme.color(self.tone.token()),
                    )),
            )
            .semantics(Semantics::new(role("banner"), self.message));
        if let Some(action) = self.action {
            node = node.child(action);
        }
        node
    }
}

/// A centered placeholder for an empty list or thread.
pub struct EmptyState<M> {
    key: NodeKey,
    title: String,
    detail: Option<String>,
    action: Option<Node<M>>,
}

impl<M: Clone + 'static> EmptyState<M> {
    /// Creates an empty state with a title.
    pub fn new(key: NodeKey, title: impl Into<String>) -> Self {
        Self {
            key,
            title: title.into(),
            detail: None,
            action: None,
        }
    }

    /// Adds a second line of guidance.
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// Adds a call to action.
    pub fn action(mut self, action: Node<M>) -> Self {
        self.action = Some(action);
        self
    }

    /// Builds the node.
    pub fn view(self, theme: &Theme) -> Node<M> {
        let mut node = Node::new(self.key)
            .layout(
                LayoutStyle::flex(Axis::Vertical)
                    .size(Size::new(Dimension::Fill, Dimension::Auto))
                    .padding(Length::units(24))
                    .gap(Length::units(8))
                    .align_self(Align::Center),
            )
            .style(
                faceta_style::Style::new().text(
                    text(theme, theme.color(ColorToken::OnSurface))
                        .size(Length::units(18))
                        .weight(faceta_style::Weight::Bold)
                        .align(faceta_style::Align::Center),
                ),
            )
            .semantics(Semantics::new(role("empty-state"), self.title.clone()));
        if let Some(detail) = self.detail {
            node = node.child(
                Node::new(NodeKey::from_static("detail"))
                    .layout(LayoutStyle::flex(Axis::Horizontal).align_self(Align::Center))
                    .style(
                        faceta_style::Style::new().text(
                            text(theme, theme.color(ColorToken::OnSurfaceMuted))
                                .align(faceta_style::Align::Center),
                        ),
                    )
                    .semantics(Semantics::new(role("empty-detail"), detail)),
            );
        }
        if let Some(action) = self.action {
            node = node.child(action);
        }
        node
    }
}

/// A dimmed placeholder shown while content loads.
pub struct Skeleton {
    key: NodeKey,
    width: Dimension,
    height: Length,
}

impl Skeleton {
    /// Creates a placeholder block.
    pub fn new(key: NodeKey, width: Dimension, height: Length) -> Self {
        Self { key, width, height }
    }

    /// Builds the node.
    pub fn view<M>(self, theme: &Theme) -> Node<M> {
        Node::new(self.key)
            .layout(
                LayoutStyle::flex(Axis::Horizontal)
                    .size(Size::new(self.width, Dimension::Length(self.height))),
            )
            .style(
                faceta_style::Style::new()
                    .background(theme.color(ColorToken::SurfaceRaised))
                    .rounded(theme.radius().left),
            )
            .semantics(Semantics::new(role("skeleton"), "Loading"))
    }
}
