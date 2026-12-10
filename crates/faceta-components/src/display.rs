//! Passive display pieces: avatars, badges, separators, and progress rings.
//!
//! None of these take focus or emit messages. They describe a value or a
//! grouping, so they carry semantics for assistive technology and nothing
//! else.

use faceta_core::identity::NodeKey;
use faceta_core::view::{Node, Semantics};
use faceta_layout::{Align, Axis, Dimension, LayoutStyle, Length, Size};
use faceta_style::{ColorToken, TextStyle, Theme, Weight};

use crate::theme::{role, text};

/// A round initial or image holder.
pub struct Avatar {
    key: NodeKey,
    initial: String,
    diameter: Length,
}

impl Avatar {
    /// Creates an avatar showing one or two initials.
    pub fn new(key: NodeKey, initial: impl Into<String>) -> Self {
        Self {
            key,
            initial: initial.into(),
            diameter: Length::units(30),
        }
    }

    /// Sets the circle diameter.
    pub fn diameter(mut self, diameter: Length) -> Self {
        self.diameter = diameter;
        self
    }

    /// Builds the node.
    pub fn view<M>(self, theme: &Theme) -> Node<M> {
        let radius = Length::new(self.diameter.get() / 2.0).unwrap_or(Length::ZERO);
        Node::new(self.key)
            .layout(
                LayoutStyle::flex(Axis::Horizontal)
                    .size(Size::new(
                        Dimension::Length(self.diameter),
                        Dimension::Length(self.diameter),
                    ))
                    .align_self(Align::Center)
                    .shrink(0),
            )
            .style(
                faceta_style::Style::new()
                    .background(theme.color(ColorToken::Accent))
                    .rounded(radius)
                    .text(
                        TextStyle::new()
                            .size(Length::units(13))
                            .weight(Weight::Medium)
                            .align(faceta_style::Align::Center)
                            .color(theme.color(ColorToken::OnAccent)),
                    ),
            )
            .semantics(Semantics::new(role("avatar"), self.initial))
    }
}

/// A small status chip.
pub struct Badge<M> {
    key: NodeKey,
    label: String,
    message: Option<M>,
}

impl<M: Clone + 'static> Badge<M> {
    /// Creates a passive badge.
    pub fn new(key: NodeKey, label: impl Into<String>) -> Self {
        Self {
            key,
            label: label.into(),
            message: None,
        }
    }

    /// Makes the badge actionable.
    pub fn on_activate(mut self, message: M) -> Self {
        self.message = Some(message);
        self
    }

    /// Builds the node.
    pub fn view(self, theme: &Theme) -> Node<M> {
        let mut semantics = Semantics::new(role("badge"), self.label);
        if let Some(message) = self.message {
            semantics =
                semantics.bind(faceta_core::view::Action::Activate, move || message.clone());
        }
        Node::new(self.key)
            .layout(
                LayoutStyle::flex(Axis::Horizontal)
                    .padding_sides(faceta_style::Insets::new(
                        Length::units(2),
                        Length::units(8),
                        Length::units(2),
                        Length::units(8),
                    ))
                    .align_self(Align::Center),
            )
            .style(
                faceta_style::Style::new()
                    .background(theme.color(ColorToken::SurfaceRaised))
                    .rounded(Length::units(999))
                    .text(
                        text(theme, theme.color(ColorToken::OnSurfaceMuted))
                            .size(Length::units(12)),
                    ),
            )
            .semantics(semantics)
    }
}

/// A thin rule between groups.
pub struct Separator {
    key: NodeKey,
    vertical: bool,
}

impl Separator {
    /// Creates a horizontal rule.
    pub fn new(key: NodeKey) -> Self {
        Self {
            key,
            vertical: false,
        }
    }

    /// Makes the rule vertical, as in a toolbar.
    pub fn vertical(mut self, vertical: bool) -> Self {
        self.vertical = vertical;
        self
    }

    /// Builds the node.
    pub fn view<M>(self, theme: &Theme) -> Node<M> {
        let line = Length::units(1);
        Node::new(self.key)
            .layout(
                LayoutStyle::flex(if self.vertical {
                    Axis::Vertical
                } else {
                    Axis::Horizontal
                })
                .size(Size::new(
                    if self.vertical {
                        Dimension::Length(line)
                    } else {
                        Dimension::Fill
                    },
                    if self.vertical {
                        Dimension::Fill
                    } else {
                        Dimension::Length(line)
                    },
                )),
            )
            .style(faceta_style::Style::new().background(theme.color(ColorToken::Outline)))
            .semantics(Semantics::new(role("separator"), "separator"))
    }
}

/// A circular progress indicator.
///
/// The node carries the value as semantics; a presenter draws the arc from the
/// resolved box, so the component stays free of vector details.
pub struct ProgressRing {
    key: NodeKey,
    value: f32,
    diameter: Length,
    label: String,
}

impl ProgressRing {
    /// Creates a ring for a fraction in `0.0..=1.0`.
    pub fn new(key: NodeKey, value: f32, label: impl Into<String>) -> Self {
        Self {
            key,
            value: value.clamp(0.0, 1.0),
            diameter: Length::units(20),
            label: label.into(),
        }
    }

    /// Sets the ring diameter.
    pub fn diameter(mut self, diameter: Length) -> Self {
        self.diameter = diameter;
        self
    }

    /// Builds the node.
    pub fn view<M>(self, _theme: &Theme) -> Node<M> {
        let percent = (self.value * 100.0).round() as u32;
        Node::new(self.key)
            .layout(
                LayoutStyle::flex(Axis::Horizontal)
                    .size(Size::new(
                        Dimension::Length(self.diameter),
                        Dimension::Length(self.diameter),
                    ))
                    .align_self(Align::Center)
                    .shrink(0),
            )
            .semantics(Semantics::new(
                role("progress"),
                format!("{} {percent}%", self.label),
            ))
    }
}
