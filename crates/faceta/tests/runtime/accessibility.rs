//! Accessibility derivation, redaction, and typography values.

use faceta::{
    core::{
        runtime::Limits,
        view::{Action, REDACTED, SemanticRole, Semantics},
    },
    headless::Headless,
    style::{Align, Color, Length, TextStyle, Weight},
};

use super::fixtures::{Counter, TestResult, host};

const SECRET: SemanticRole = SemanticRole::new("fixture", "secret");

#[test]
fn a_sensitive_name_is_redacted_in_the_published_snapshot() -> TestResult {
    let app = SecretApp;
    let host = Headless::new(app, (), Limits::default())?;
    let snapshot = host.runtime().snapshot();
    let node = snapshot.nodes().first().ok_or("missing node")?;
    let semantics = node.semantics().ok_or("missing semantics")?;
    assert_eq!(semantics.name(), REDACTED);
    assert!(semantics.is_sensitive());
    Ok(())
}

struct SecretApp;

impl faceta::core::runtime::Application for SecretApp {
    type State = ();
    type Message = ();
    type Effect = ();

    fn view(&self, (): &()) -> Vec<faceta::core::view::Node<()>> {
        let key = "secret"
            .parse()
            .unwrap_or_else(|_| faceta::core::identity::NodeKey::from_static("secret"));
        vec![
            faceta::core::view::Node::new(key)
                .semantics(Semantics::new(SECRET, "hunter2").sensitive(true)),
        ]
    }

    fn update(&self, (): &mut (), (): (), _: &mut faceta::core::runtime::Update<'_, (), ()>) {}
}

#[test]
fn actions_are_advertised_only_while_enabled() {
    let role = SemanticRole::new("fixture", "button");
    let enabled = faceta::core::a11y::Accessibility::new(role);
    assert_eq!(enabled.actions(&[Action::Activate]), vec![Action::Activate]);
    assert!(enabled.state().enabled);

    let disabled = faceta::core::a11y::Accessibility::new(role).enabled(false);
    assert!(disabled.actions(&[Action::Activate]).is_empty());
    assert!(!disabled.state().enabled);

    let selected = faceta::core::a11y::Accessibility::new(role)
        .selected(true)
        .expanded(true)
        .with_label("Toggle")
        .with_hint("Press Enter");
    assert!(selected.state().selected);
    assert!(selected.state().expanded);
    assert_eq!(selected.label(), Some("Toggle"));
    assert_eq!(selected.hint(), Some("Press Enter"));
}

#[test]
fn sensitive_accessibility_marker_is_preserved() {
    let role = SemanticRole::new("fixture", "field");
    let element = faceta::core::a11y::Accessibility::new(role).sensitive(true);
    assert!(element.is_sensitive());
}

#[test]
fn typography_is_declarative() {
    let style = TextStyle::new()
        .size(Length::units(14))
        .weight(Weight::Bold)
        .align(Align::Center)
        .color(Color::rgb(10, 20, 30))
        .line_gap(Length::units(2));
    assert_eq!(style.size, Some(Length::units(14)));
    assert_eq!(style.weight, Weight::Bold);
    assert_eq!(style.align, Align::Center);
    assert_eq!(style.color, Some(Color::rgb(10, 20, 30)));
    assert_eq!(style.line_gap, Length::units(2));
    // A fresh style inherits everything.
    let inherited = TextStyle::new();
    assert_eq!(inherited.size, None);
    assert_eq!(inherited.weight, Weight::Regular);
}

#[test]
fn the_fixture_host_still_works() -> TestResult {
    let (host, _, _) = host()?;
    let _: &Headless<Counter> = &host;
    Ok(())
}
