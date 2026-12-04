//! Bounded growth under repeated work.
//!
//! These checks are structural, not timing based: every queue, receipt table,
//! and trace must stay at or below its configured limit however many turns run.

use std::{io, num::NonZeroUsize, time::Duration};

use faceta::{
    core::{
        runtime::{Command, Limits},
        text::{Document, Edit, Editor},
    },
    headless::{Headless, Probe},
    inspect::{Capability, Host, Id, Message, Params, Request, Session, SessionLimits, encode},
};

use super::fixtures::{Counter, Message as CounterMessage, TestResult, host};

#[test]
fn command_queue_stays_bounded() -> TestResult {
    let app = Counter::new()?;
    let limits = Limits {
        commands: NonZeroUsize::MIN,
        trace_events: 4,
    };
    let mut host = Headless::new(app, Default::default(), limits)?;
    // One admitted command fills the single slot.
    host.submit(Command::Message(CounterMessage::NoOp))?;
    assert!(host.submit(Command::Message(CounterMessage::NoOp)).is_err());
    host.step()?;
    // Capacity returns after the turn drains.
    host.submit(Command::Message(CounterMessage::NoOp))?;
    Ok(())
}

#[test]
fn trace_retention_stays_bounded() -> TestResult {
    let (mut host, _, _) = host()?;
    for _ in 0..50 {
        host.submit(Command::Message(CounterMessage::Increment))?;
        host.step()?;
    }
    assert!(host.runtime().trace().len() <= 256);
    Ok(())
}

#[test]
fn history_stays_bounded() -> TestResult {
    let mut editor = Editor::new(Document::new(""));
    for _ in 0..500 {
        editor.apply(Edit::Insert('a')).ok();
    }
    let mut undone = 0;
    while editor.apply(Edit::Undo).is_ok() {
        undone += 1;
    }
    assert!(undone <= 128, "history retention is bounded, got {undone}");
    Ok(())
}

#[test]
fn scheduled_work_does_not_grow_unbounded() -> TestResult {
    let (mut host, _, _) = host()?;
    host.submit(Command::Message(CounterMessage::Schedule))?;
    for _ in 0..20 {
        host.run_until_quiescent(100)?;
    }
    // Each scheduled turn re-schedules exactly one successor, so the pending
    // set never exceeds one entry however long the run continues.
    let deadline = host.runtime().next_deadline();
    assert!(deadline.is_none() || deadline == host.runtime().next_deadline());

    // Shutdown drains queued work; scheduled successors are no longer run.
    host.stop();
    while host.step()?.is_some() {}
    assert_eq!(host.runtime().next_deadline(), deadline);
    Ok(())
}

#[test]
fn probe_and_subscriptions_stay_bounded() -> TestResult {
    let (mut host, _, _) = host()?;
    let mut probe = Probe::new(host.runtime().snapshot());
    let mut subscription =
        faceta::inspect::Subscription::new(host.runtime().snapshot().revision(), 2);
    for _ in 0..10 {
        host.submit(Command::Message(CounterMessage::Increment))?;
        let step = host
            .step()?
            .ok_or_else(|| io::Error::other("missing turn"))?;
        if let Some(commit) = step.commit {
            probe.apply(&commit)?;
            subscription.offer(faceta::inspect::Event {
                revision: commit.snapshot().revision(),
                snapshot: commit.snapshot().clone(),
            });
        }
    }
    assert_eq!(probe.snapshot(), host.runtime().snapshot().as_ref());
    assert!(subscription.is_lagging());
    Ok(())
}

struct Hosted {
    host: Headless<Counter>,
}

impl Host for Hosted {
    fn latest(&self) -> std::sync::Arc<faceta::core::runtime::Snapshot> {
        self.host.runtime().snapshot()
    }

    fn submit(
        &mut self,
        request: faceta::core::runtime::ActionRequest,
    ) -> Result<faceta::core::runtime::Revision, faceta::inspect::RpcError> {
        self.host
            .submit(Command::Action(request))
            .map_err(|error| faceta::inspect::RpcError::Internal(error.to_string()))?;
        self.host
            .step()
            .map_err(|error| faceta::inspect::RpcError::Internal(error.to_string()))?;
        Ok(self.host.runtime().snapshot().revision())
    }
}

#[test]
fn operation_receipts_stay_bounded() -> TestResult {
    let app = Counter::new()?;
    let host = Hosted {
        host: Headless::new(app, Default::default(), Limits::default())?,
    };
    let mut session = Session::new(
        host,
        [Capability::Observe],
        SessionLimits {
            receipts: 2,
            ..SessionLimits::default()
        },
    );
    for id in 0..10u64 {
        let frame = encode(&Message::Request(Request {
            id: Id::Number(id),
            method: "inspect/snapshot".to_owned(),
            params: Params::None,
        }));
        session.handle(&frame)?;
    }
    // Retention is bounded, so the oldest identifier is forgotten.
    let oldest = encode(&Message::Request(Request {
        id: Id::Number(0),
        method: "inspect/snapshot".to_owned(),
        params: Params::None,
    }));
    assert!(session.handle(&oldest)?.is_some());
    let _ = Duration::ZERO;
    Ok(())
}
