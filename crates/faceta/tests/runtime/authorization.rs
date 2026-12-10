//! Authorization, operation identity, deadlines and receipt retention.

use std::sync::Arc;

use faceta::{
    core::{
        runtime::{ActionRequest, Command, Limits, Revision, Snapshot},
        view::Action,
    },
    headless::Headless,
    inspect::{
        Capability, Host, Id, Message, Outcome, Params, Request, ResultValue, RpcError, Session,
        SessionLimits, decode, encode,
    },
};

use super::fixtures::{COUNTER, Counter, TestResult, host, node_id, value};

struct Hosted {
    host: Headless<Counter>,
    submitted: usize,
}

impl Host for Hosted {
    fn latest(&self) -> Arc<Snapshot> {
        self.host.runtime().snapshot()
    }

    fn submit(&mut self, request: ActionRequest) -> Result<Revision, RpcError> {
        self.submitted += 1;
        self.host
            .submit(Command::Action(request))
            .map_err(|error| RpcError::Internal(error.to_string()))?;
        self.host
            .step()
            .map_err(|error| RpcError::Internal(error.to_string()))?;
        Ok(self.host.runtime().snapshot().revision())
    }
}

fn session(
    capabilities: &[Capability],
    limits: SessionLimits,
) -> TestResult<(
    Session<Hosted>,
    faceta::core::identity::SemanticPath,
    faceta::core::identity::SemanticPath,
)> {
    let (host, trigger, output) = host()?;
    Ok((
        Session::new(Hosted { host, submitted: 0 }, capabilities.to_vec(), limits),
        trigger,
        output,
    ))
}

fn request(id: u64, method: &str, params: Params) -> String {
    encode(&Message::Request(Request {
        id: Id::Number(id),
        method: method.to_owned(),
        params,
    }))
}

fn notification(method: &str, params: Params) -> String {
    encode(&Message::Notification {
        method: method.to_owned(),
        params,
    })
}

fn activate(path: &str) -> Params {
    Params::Action {
        path: path.to_owned(),
        action: "activate".to_owned(),
    }
}

fn outcome(session: &mut Session<Hosted>, frame: &str) -> TestResult<Option<Outcome>> {
    let reply = session.handle(frame)?;
    Ok(reply.and_then(|frame| match decode(&frame) {
        Ok(Message::Response { outcome, .. }) => Some(outcome),
        _ => None,
    }))
}

#[test]
fn notifications_cannot_bypass_mutation_authority() -> TestResult {
    let (mut session, trigger, _) = session(&[Capability::Observe], SessionLimits::default())?;
    let path = trigger.as_str().to_owned();
    let before = value(&session.host().latest(), &trigger)?.to_owned();

    let reply = session.handle(&notification("inspect/action", activate(&path)))?;
    assert_eq!(reply, None, "a notification never produces a reply");
    assert_eq!(session.host().submitted, 0, "no action was admitted");
    assert_eq!(value(&session.host().latest(), &trigger)?, before);
    Ok(())
}

#[test]
fn notifications_share_the_request_admission_path() -> TestResult {
    let (mut session, trigger, output) = session(&[Capability::Mutate], SessionLimits::default())?;
    let path = trigger.as_str().to_owned();
    let before = value(&session.host().latest(), &output)?.to_owned();

    session.handle(&notification("inspect/action", activate(&path)))?;
    assert_eq!(session.host().submitted, 1);
    assert_ne!(value(&session.host().latest(), &output)?, before);
    Ok(())
}

#[test]
fn conflicting_reuse_of_an_operation_id_is_rejected() -> TestResult {
    let (mut session, trigger, _) = session(&[Capability::Observe], SessionLimits::default())?;

    let first = outcome(&mut session, &request(1, "inspect/snapshot", Params::None))?;
    assert!(matches!(first, Some(Outcome::Ok(ResultValue::Revision(_)))));

    // Same identifier, different operation: never replay another outcome.
    let conflict = outcome(
        &mut session,
        &request(1, "inspect/tree", Params::Path(trigger.as_str().to_owned())),
    )?;
    assert_eq!(conflict, Some(Outcome::Err(RpcError::OperationConflict)));

    // Same identifier, same operation: the retained outcome is returned.
    let repeat = outcome(&mut session, &request(1, "inspect/snapshot", Params::None))?;
    assert_eq!(repeat, first);
    Ok(())
}

#[test]
fn an_expired_deadline_is_rejected_before_any_effect() -> TestResult {
    let (mut session, trigger, _) = session(
        &[Capability::Mutate],
        SessionLimits {
            receipts: 4,
            ..SessionLimits::default()
        },
    )?;
    session.set_now(10);
    session.set_deadline(5);
    let path = trigger.as_str().to_owned();
    let before = value(&session.host().latest(), &trigger)?.to_owned();

    let result = outcome(&mut session, &request(1, "inspect/action", activate(&path)))?;
    assert_eq!(result, Some(Outcome::Err(RpcError::Expired)));
    assert_eq!(session.host().submitted, 0, "the mutation never ran");
    assert_eq!(value(&session.host().latest(), &trigger)?, before);
    Ok(())
}

#[test]
fn zero_receipt_capacity_retains_nothing_and_stays_bounded() -> TestResult {
    let (mut session, _, _) = session(
        &[Capability::Observe],
        SessionLimits {
            receipts: 0,
            ..SessionLimits::default()
        },
    )?;
    for id in 0..8 {
        let result = outcome(&mut session, &request(id, "inspect/snapshot", Params::None))?;
        assert!(matches!(result, Some(Outcome::Ok(_))));
    }
    assert_eq!(session.retained_receipts(), 0);
    Ok(())
}

#[test]
fn receipts_are_evicted_in_admission_order() -> TestResult {
    let (mut session, _, _) = session(
        &[Capability::Observe],
        SessionLimits {
            receipts: 2,
            ..SessionLimits::default()
        },
    )?;
    for id in 1..=3 {
        outcome(&mut session, &request(id, "inspect/snapshot", Params::None))?;
    }
    assert_eq!(session.retained_receipts(), 2);
    // 1 was evicted, so it is a new operation again instead of a replay.
    let again = outcome(&mut session, &request(1, "inspect/snapshot", Params::None))?;
    assert!(matches!(again, Some(Outcome::Ok(_))));
    Ok(())
}

#[test]
fn a_node_bound_action_from_a_removed_control_is_rejected() -> TestResult {
    use faceta::core::runtime::Outcome as RuntimeOutcome;

    let (host, trigger, _) = host()?;
    let mut host = host;
    let stale = node_id(&host.runtime().snapshot(), &trigger)?;
    host.submit(Command::Message(super::fixtures::Message::SetMode(
        super::fixtures::Mode::Removed,
    )))?;
    host.step()?;

    let revision = host.runtime().snapshot().revision();
    host.submit(Command::Action(
        ActionRequest::new(stale, Action::Activate).at_revision(revision),
    ))?;
    let step = host
        .step()?
        .ok_or_else(|| std::io::Error::other("expected a receipt"))?;
    assert!(matches!(step.receipt.outcome, RuntimeOutcome::Rejected(_)));
    Ok(())
}

#[test]
fn a_foreign_runtime_revision_is_rejected() -> TestResult {
    use faceta::core::{
        identity::RuntimeId,
        runtime::{Outcome as RuntimeOutcome, Revision},
    };

    let (mut host, trigger, _) = host()?;
    let target = node_id(&host.runtime().snapshot(), &trigger)?;
    let local = host.runtime().snapshot().revision();
    let foreign = Revision::for_test(RuntimeId::for_test(local.runtime_id().get() + 1), 0);
    let _ = COUNTER;

    host.submit(Command::Action(
        ActionRequest::new(target, Action::Activate).at_revision(foreign),
    ))?;
    let step = host
        .step()?
        .ok_or_else(|| std::io::Error::other("expected a receipt"))?;
    assert!(matches!(step.receipt.outcome, RuntimeOutcome::Rejected(_)));
    Ok(())
}

#[test]
fn limits_are_configured_independently_of_the_host() -> TestResult {
    let (host, _, _) = host()?;
    let _ = host;
    let limits = Limits::default();
    assert!(limits.commands.get() > 0);
    Ok(())
}
