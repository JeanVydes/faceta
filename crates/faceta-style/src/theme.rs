//! Semantic style tokens and the states that select between them.
//!
//! A theme maps intent (surface, accent, danger) and interaction state
//! (hovered, focused, pressed, disabled) to concrete values. It sits above the
//! raw vocabulary: the values themselves stay in this crate's other modules.

use super::{Color, Insets, Length, Lerp, Size, TextStyle};

/// A color chosen by meaning rather than by value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ColorToken {
    /// Base application background.
    Surface,
    /// Raised background such as a panel or dialog.
    SurfaceRaised,
    /// Primary content.
    OnSurface,
    /// Secondary content.
    OnSurfaceMuted,
    /// Interactive accent.
    Accent,
    /// Content on the accent.
    OnAccent,
    /// Separators and outlines.
    Outline,
    /// Destructive or error emphasis.
    Danger,
}

/// The interaction state of a node at one revision.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct VisualState {
    /// A pointer is over the node.
    pub hovered: bool,
    /// The node holds logical focus.
    pub focused: bool,
    /// A press started on the node and has not been released.
    pub pressed: bool,
    /// The node rejects interaction.
    pub disabled: bool,
}

impl VisualState {
    /// The neutral resting state.
    pub const REST: Self = Self {
        hovered: false,
        focused: false,
        pressed: false,
        disabled: false,
    };

    /// Returns the state with hover set.
    pub const fn hovered(mut self) -> Self {
        self.hovered = true;
        self
    }

    /// Returns the state with focus set.
    pub const fn focused(mut self) -> Self {
        self.focused = true;
        self
    }

    /// Returns the state with press set.
    pub const fn pressed(mut self) -> Self {
        self.pressed = true;
        self
    }

    /// Returns the state marked disabled, which clears the others.
    pub const fn disabled(mut self) -> Self {
        self.disabled = true;
        self.hovered = false;
        self.pressed = false;
        self
    }

    /// A stable index for the state, used to cache resolved styles.
    ///
    /// Hover, focus, and press are independent flags, so all eight
    /// combinations have distinct indices, and disabled is its own index.
    pub const fn index(self) -> usize {
        if self.disabled {
            return 8;
        }
        (self.pressed as usize) << 2 | (self.focused as usize) << 1 | self.hovered as usize
    }
}

/// A resolved set of tokens for one state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StateStyle {
    /// Background color.
    pub background: Color,
    /// Text color.
    pub foreground: Color,
    /// Outline color.
    pub outline: Color,
    /// Corner radius.
    pub radius: Length,
    /// Opacity.
    pub opacity: f32,
}

/// The colors and scales an application resolves tokens from.
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    palette: [Color; 8],
    spacing: Size<Length>,
    radius: Insets<Length>,
    text: TextStyle,
}

impl Theme {
    /// Creates a theme from a palette, scales, and base text style.
    pub fn new(
        palette: [Color; 8],
        spacing: Size<Length>,
        radius: Insets<Length>,
        text: TextStyle,
    ) -> Self {
        Self {
            palette,
            spacing,
            radius,
            text,
        }
    }

    /// A dark theme suitable for low-light environments.
    pub fn dark() -> Self {
        Self::new(
            [
                Color::rgb(24, 24, 27),
                Color::rgb(39, 39, 42),
                Color::rgb(244, 244, 245),
                Color::rgb(161, 161, 170),
                Color::rgb(37, 99, 235),
                Color::rgb(255, 255, 255),
                Color::rgb(63, 63, 70),
                Color::rgb(220, 38, 38),
            ],
            Size::new(Length::units(8), Length::units(12)),
            Insets::all(Length::units(6)),
            TextStyle::new().size(Length::units(14)),
        )
    }

    /// A light theme suitable for bright environments.
    pub fn light() -> Self {
        Self::new(
            [
                Color::rgb(250, 250, 250),
                Color::rgb(255, 255, 255),
                Color::rgb(24, 24, 27),
                Color::rgb(82, 82, 91),
                Color::rgb(37, 99, 235),
                Color::rgb(255, 255, 255),
                Color::rgb(212, 212, 216),
                Color::rgb(185, 28, 28),
            ],
            Size::new(Length::units(8), Length::units(12)),
            Insets::all(Length::units(6)),
            TextStyle::new().size(Length::units(14)),
        )
    }

    /// Resolves one color token.
    pub fn color(&self, token: ColorToken) -> Color {
        let index = match token {
            ColorToken::Surface => 0,
            ColorToken::SurfaceRaised => 1,
            ColorToken::OnSurface => 2,
            ColorToken::OnSurfaceMuted => 3,
            ColorToken::Accent => 4,
            ColorToken::OnAccent => 5,
            ColorToken::Outline => 6,
            ColorToken::Danger => 7,
        };
        self.palette.get(index).copied().unwrap_or(Color::BLACK)
    }

    /// Returns the spacing scale.
    pub fn spacing(&self) -> Size<Length> {
        self.spacing
    }

    /// Returns the radius scale.
    pub fn radius(&self) -> Insets<Length> {
        self.radius
    }

    /// Returns the base text style.
    pub fn text(&self) -> &TextStyle {
        &self.text
    }

    /// Resolves a node's appearance from its declared style and state.
    ///
    /// The declared style is the base. Hover, focus, and press only adjust the
    /// background and outline, so a node keeps its own colors while gaining
    /// the standard feedback. Disabled styles win over every other state.
    pub fn resolve(&self, declared: &super::Style, state: VisualState) -> super::Style {
        let mut resolved = declared.clone();
        if state.disabled {
            resolved.opacity = resolved.opacity.min(0.5);
            return resolved;
        }
        if let Some(background) = declared.background {
            let adjusted = if state.pressed {
                background.lerp(self.color(ColorToken::Outline), 0.35)
            } else if state.hovered {
                background.lerp(self.color(ColorToken::SurfaceRaised), 0.25)
            } else {
                background
            };
            resolved.background = Some(adjusted);
        }
        if state.focused {
            resolved.border = Some(super::Border::all(
                super::Length::units(1),
                self.color(ColorToken::OnSurface),
            ));
        }
        resolved
    }

    /// Resolves the style of an interactive surface in one state.
    ///
    /// Disabled elements drop to muted content and reduced opacity. Pressed
    /// elements darken toward the outline. Hovered elements lighten toward the
    /// raised surface. Focused elements keep their fill but take the accent
    /// outline.
    pub fn interactive(&self, state: VisualState) -> StateStyle {
        if state.disabled {
            return StateStyle {
                background: self.color(ColorToken::Surface),
                foreground: self.color(ColorToken::OnSurfaceMuted),
                outline: self.color(ColorToken::Outline),
                radius: self.radius.left,
                opacity: 0.5,
            };
        }
        let mut background = self.color(ColorToken::Accent);
        if state.pressed {
            background = background.lerp(self.color(ColorToken::Outline), 0.35);
        } else if state.hovered {
            background = background.lerp(self.color(ColorToken::SurfaceRaised), 0.25);
        }
        StateStyle {
            background,
            foreground: self.color(ColorToken::OnAccent),
            outline: if state.focused {
                self.color(ColorToken::OnSurface)
            } else {
                self.color(ColorToken::Outline)
            },
            radius: self.radius.left,
            opacity: 1.0,
        }
    }

    /// Resolves the style of a passive surface such as a panel.
    pub fn surface(&self, raised: bool) -> StateStyle {
        StateStyle {
            background: self.color(if raised {
                ColorToken::SurfaceRaised
            } else {
                ColorToken::Surface
            }),
            foreground: self.color(ColorToken::OnSurface),
            outline: self.color(ColorToken::Outline),
            radius: self.radius.top,
            opacity: 1.0,
        }
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::dark()
    }
}
