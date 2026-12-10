//! Shared pieces every component composes from.
//!
//! A component never invents colors or metrics: it resolves them from the
//! application's [`Theme`] and the interaction state the presenter observed.
//! This module owns that translation so each component stays about its own
//! structure.

use faceta_core::view::{Interaction, SemanticRole};
use faceta_style::{Color, ColorToken, Length, Style, TextStyle, Theme, VisualState};

/// The semantic namespace every role in this library uses.
pub const NAMESPACE: &str = "faceta";

/// Builds a role in this library's namespace.
pub fn role(name: &'static str) -> SemanticRole {
    SemanticRole::new(NAMESPACE, name)
}

/// Turns the presenter's interaction flags into a style state.
pub fn state(interaction: Interaction, disabled: bool) -> VisualState {
    if disabled {
        return VisualState::REST.disabled();
    }
    VisualState {
        hovered: interaction.hovered,
        focused: interaction.focused,
        pressed: interaction.pressed,
        disabled: false,
    }
}

/// Resolves a color token from the theme.
pub fn color(theme: &Theme, token: ColorToken) -> Color {
    theme.color(token)
}

/// Resolves the corner radius a component uses for a size.
pub fn radius(theme: &Theme) -> Length {
    theme.radius().left
}

/// Builds the text style of a component from the theme.
pub fn text(theme: &Theme, color: Color) -> TextStyle {
    (*theme.text()).color(color)
}

/// A filled box in one state, used by buttons and badges.
pub fn filled(theme: &Theme, state: VisualState, accent: bool) -> Style {
    let resolved = if accent {
        theme.interactive(state)
    } else {
        theme.surface(false)
    };
    let mut style = Style::new()
        .background(resolved.background)
        .rounded(resolved.radius);
    if state.focused {
        style = style.border(faceta_style::Border::all(
            Length::units(1),
            resolved.outline,
        ));
    }
    style
}
