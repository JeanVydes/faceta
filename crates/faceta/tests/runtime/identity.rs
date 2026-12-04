use faceta::{
    core::{
        identity::SemanticPath,
        runtime::{ActionRequest, Command, Fault, Outcome, Rejection, StartError},
        view::{Action, ActionError},
    },
    headless::Headless,
};

use super::fixtures::{
    Counter, LABEL, Message, Mode, State, TestResult, apply, host, node_id, step, value,
};

#[test]
fn validates_canonical_semantic_paths() {
    for invalid in [
        "",
        "/",
        "counter",
        "/counter/",
        "/counter//value",
        "/./value",
        "/../value",
        "/a b",
        "/a\n",
    ] {
        assert!(invalid.parse::<SemanticPath>().is_err(), "{invalid:?}");
    }
    assert!("/editor/漢字".parse::<SemanticPath>().is_ok());
}

#[test]
fn retires_a_handle_on_remount_and_role_replacement() -> TestResult {
    let (mut host, path, _) = host()?;
    let original = node_id(&host.runtime().snapshot(), &path)?;
    apply(
        &mut host,
        Command::Message(Message::SetMode(Mode::Disabled)),
    )?;
    assert_eq!(node_id(&host.runtime().snapshot(), &path)?, original);
    host.submit(Command::Action(ActionRequest::new(
        original,
        Action::Activate,
    )))?;
    assert_eq!(
        step(&mut host)?.receipt.outcome,
        Outcome::Rejected(Rejection::Action(ActionError::Disabled))
    );

    apply(&mut host, Command::Message(Message::SetMode(Mode::Removed)))?;
    assert!(host.runtime().snapshot().find(&path).is_none());
    apply(&mut host, Command::Message(Message::SetMode(Mode::Enabled)))?;
    let remounted = node_id(&host.runtime().snapshot(), &path)?;
    assert_ne!(remounted, original);
    host.submit(Command::Action(ActionRequest::new(
        original,
        Action::Activate,
    )))?;
    assert_eq!(
        step(&mut host)?.receipt.outcome,
        Outcome::Rejected(Rejection::StaleTarget)
    );

    apply(
        &mut host,
        Command::Message(Message::SetMode(Mode::Replaced)),
    )?;
    let snapshot = host.runtime().snapshot();
    let replacement = node_id(&snapshot, &path)?;
    assert_ne!(replacement, remounted);
    assert_eq!(
        snapshot
            .find(&path)
            .and_then(|node| node.semantics())
            .map(|semantics| semantics.role()),
        Some(LABEL)
    );
    host.submit(Command::Action(ActionRequest::new(
        replacement,
        Action::Activate,
    )))?;
    assert_eq!(
        step(&mut host)?.receipt.outcome,
        Outcome::Rejected(Rejection::Action(ActionError::Unsupported))
    );
    Ok(())
}

#[test]
fn rejects_a_handle_from_another_runtime() -> TestResult {
    let (first, path, _) = host()?;
    let (mut second, _, _) = host()?;
    let target = node_id(&first.runtime().snapshot(), &path)?;
    let observed = second.runtime().snapshot();
    second.submit(Command::Action(ActionRequest::new(
        target,
        Action::Activate,
    )))?;
    let receipt = step(&mut second)?.receipt;
    assert_eq!(receipt.outcome, Outcome::Rejected(Rejection::StaleTarget));
    assert_eq!(receipt.revision, observed.revision());
    Ok(())
}

#[test]
fn rejects_duplicate_paths_in_the_initial_view() -> TestResult {
    let app = Counter::new()?;
    let duplicate = app.output.clone();
    let state = State::with_mode(Mode::Duplicate);
    assert!(matches!(
        Headless::new(app, state, Default::default()),
        Err(StartError::InitialView(Fault::DuplicatePath(path))) if path == duplicate
    ));
    Ok(())
}

#[test]
fn dispatch_validates_actions_against_the_committed_control_state() -> TestResult {
    let (mut host, path, output) = host()?;
    let id = node_id(&host.runtime().snapshot(), &path)?;
    host.submit(Command::Message(Message::SetMode(Mode::Disabled)))?;
    let activation = host.submit(Command::Action(ActionRequest::new(id, Action::Activate)))?;

    let updated = step(&mut host)?;
    assert_eq!(updated.receipt.outcome, Outcome::Applied);
    let rejected = step(&mut host)?;
    assert_eq!(rejected.receipt.command, activation);
    assert_eq!(rejected.receipt.revision, updated.receipt.revision);
    assert_eq!(
        rejected.receipt.outcome,
        Outcome::Rejected(Rejection::Action(ActionError::Disabled))
    );
    let snapshot = host.runtime().snapshot();
    assert_eq!(value(&snapshot, &output)?, "0 at 0 ms");
    assert_eq!(
        snapshot
            .find(&path)
            .and_then(|node| node.semantics())
            .map(|semantics| semantics.actions().is_empty()),
        Some(true)
    );
    Ok(())
}

#[test]
fn a_node_advertises_every_bound_action_in_order() -> TestResult {
    use faceta::core::identity::NodeKey;
    use faceta::core::runtime::{Application, Limits, Update};
    use faceta::core::view::{Node, SemanticRole, Semantics};

    struct Multi;
    impl Application for Multi {
        type State = ();
        type Message = &'static str;
        type Effect = ();

        fn view(&self, (): &()) -> Vec<Node<Self::Message>> {
            vec![
                Node::new(NodeKey::from_static("multi")).semantics(
                    Semantics::new(SemanticRole::new("test", "multi"), "multi")
                        // Order of binding is the order advertised.
                        .bind(Action::Change, || "changed")
                        .bind(Action::Activate, || "activated")
                        // Re-binding replaces the factory but keeps the slot.
                        .bind(Action::Change, || "changed again"),
                ),
            ]
        }

        fn update(&self, (): &mut (), _: Self::Message, _: &mut Update<'_, Self::Message, ()>) {}
    }

    let host = Headless::new(Multi, (), Limits::default())?;
    let snapshot = host.runtime().snapshot();
    let node = snapshot.nodes().first().ok_or("missing node")?;
    let semantics = node.semantics().ok_or("missing semantics")?;
    assert_eq!(semantics.actions(), &[Action::Change, Action::Activate][..]);
    assert_eq!(Action::from_name("scroll"), Some(Action::Scroll));
    assert_eq!(Action::from_name("nope"), None);
    assert_eq!(Action::ALL.len(), 11);
    Ok(())
}

#[test]
fn an_action_request_carries_its_payload_and_preconditions() -> TestResult {
    use faceta::core::runtime::{ActionRequest, Payload};

    let (host, path, _) = host()?;
    let snapshot = host.runtime().snapshot();
    let target = snapshot.find(&path).ok_or("missing target")?.id();
    let request = ActionRequest::new(target, Action::Change)
        .with_payload(Payload::Text("ñ".to_owned()))
        .at_revision(snapshot.revision());
    assert_eq!(request.action(), Action::Change);
    assert_eq!(request.target(), target);
    assert_eq!(request.payload(), &Payload::Text("ñ".to_owned()));
    assert_eq!(request.expected_revision(), Some(snapshot.revision()));
    // The payload is part of equality, so two requests differ by it.
    let other =
        ActionRequest::new(target, Action::Change).with_payload(Payload::Text("x".to_owned()));
    assert_ne!(request, other);
    Ok(())
}
