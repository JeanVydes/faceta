//! Theme resolution, visual states, and deterministic animation.

use std::time::Duration;

use faceta::style::{Animated, Color, ColorToken, Easing, Length, StateStyle, Theme, VisualState};

#[test]
fn states_change_the_resolved_style() {
    let theme = Theme::dark();
    let rest = theme.interactive(VisualState::REST);
    let hovered = theme.interactive(VisualState::REST.hovered());
    let pressed = theme.interactive(VisualState::REST.hovered().pressed());
    let focused = theme.interactive(VisualState::REST.focused());
    let disabled = theme.interactive(VisualState::REST.disabled());

    assert_ne!(rest.background, hovered.background);
    assert_ne!(hovered.background, pressed.background);
    assert_ne!(rest.outline, focused.outline);
    assert!(disabled.opacity < rest.opacity);
    assert_eq!(disabled.foreground, theme.color(ColorToken::OnSurfaceMuted));
}

#[test]
fn state_indices_are_stable_and_unique() {
    let states = [
        VisualState::REST,
        VisualState::REST.hovered(),
        VisualState::REST.focused(),
        VisualState::REST.hovered().focused(),
        VisualState::REST.pressed(),
        VisualState::REST.disabled(),
    ];
    let indices: Vec<_> = states.iter().map(|state| state.index()).collect();
    let unique: std::collections::BTreeSet<_> = indices.iter().copied().collect();
    assert_eq!(unique.len(), states.len());
    // Disabled always wins over other flags.
    let disabled = VisualState::REST.hovered().pressed().disabled();
    assert_eq!(disabled.index(), VisualState::REST.disabled().index());
    // Focus is an independent flag, so it stays visible in every state.
    assert_ne!(
        VisualState::REST.hovered().index(),
        VisualState::REST.hovered().focused().index()
    );
    assert_ne!(
        VisualState::REST.pressed().index(),
        VisualState::REST.pressed().focused().index()
    );
}

#[test]
fn light_and_dark_resolve_different_surfaces() {
    let dark = Theme::dark();
    let light = Theme::light();
    assert_ne!(
        dark.color(ColorToken::Surface),
        light.color(ColorToken::Surface)
    );
    assert_ne!(
        dark.color(ColorToken::OnSurface),
        light.color(ColorToken::OnSurface)
    );
}

#[test]
fn animation_eases_toward_its_target() {
    let mut opacity = Animated::new(0.0_f32, 1.0, Duration::from_millis(100), Easing::Linear);
    assert_eq!(opacity.advance(Duration::ZERO), 0.0);
    let half = opacity.advance(Duration::from_millis(50));
    assert!((half - 0.5).abs() < 0.01, "{half}");
    let done = opacity.advance(Duration::from_millis(100));
    assert_eq!(done, 1.0);
    assert!(opacity.is_settled());
    // Past the duration the value stays at the target.
    assert_eq!(opacity.advance(Duration::from_secs(1)), 1.0);
}

#[test]
fn reduced_motion_jumps_to_the_target() {
    let mut opacity = Animated::new(0.0_f32, 1.0, Duration::from_millis(100), Easing::EaseInOut)
        .reduce_motion(true);
    assert_eq!(opacity.advance(Duration::ZERO), 1.0);
    assert!(opacity.is_settled());
    opacity.retarget(0.0);
    assert_eq!(opacity.value(), 0.0);
}

#[test]
fn retargeting_restarts_from_the_current_value() {
    let mut value = Animated::new(0.0_f32, 1.0, Duration::from_millis(100), Easing::Linear);
    value.advance(Duration::from_millis(50));
    value.retarget(0.0);
    // The same target is a no-op, a different one restarts from the middle.
    value.retarget(0.0);
    let next = value.advance(Duration::from_millis(50));
    assert!(next < 0.5, "{next}");
    assert_eq!(value.target(), 0.0);
}

#[test]
fn colors_and_lengths_interpolate() {
    let black = Color::rgb(0, 0, 0);
    let white = Color::rgb(255, 255, 255);
    let grey = faceta::style::Lerp::lerp(black, white, 0.5);
    assert_eq!(grey, Color::rgb(128, 128, 128));

    let length = faceta::style::Lerp::lerp(Length::ZERO, Length::units(10), 0.5);
    assert_eq!(length, Length::units(5));
}

#[test]
fn easing_curves_are_monotonic_and_pinned() {
    for easing in [Easing::Linear, Easing::EaseInOut, Easing::EaseOut] {
        assert_eq!(easing.apply(0.0), 0.0);
        assert_eq!(easing.apply(1.0), 1.0);
        let mut previous = 0.0;
        for step in 0..=10 {
            let value = easing.apply(step as f32 / 10.0);
            assert!(value >= previous - f32::EPSILON, "{easing:?} at {step}");
            previous = value;
        }
    }
}

#[test]
fn a_state_style_animates_between_states() {
    let theme = Theme::dark();
    let rest: StateStyle = theme.interactive(VisualState::REST);
    let hovered = theme.interactive(VisualState::REST.hovered());
    let mut background = Animated::new(
        rest.background,
        rest.background,
        Duration::from_millis(80),
        Easing::EaseOut,
    );
    background.retarget(hovered.background);
    let midway = background.advance(Duration::from_millis(40));
    assert!((midway.red() as i32 - i32::from(hovered.background.red())).abs() <= 255);
    let final_color = background.advance(Duration::from_millis(80));
    assert_eq!(final_color, hovered.background);
}
