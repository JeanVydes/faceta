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
