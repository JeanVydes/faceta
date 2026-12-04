use std::{num::NonZeroUsize, time::Duration};

use faceta::{
    core::runtime::{
        CancelReason, Command, DriveError, Fault, Limits, Outcome, Runtime, Status, SubmitError,
        TraceEvent,
    },
    headless::Headless,
};

use super::fixtures::{Counter, Message, State, TestResult, host, step, value};

#[test]
fn reserves_capacity_and_admits_deferred_work_after_publication() -> TestResult {
    let app = Counter::new()?;
    let output = app.output.clone();
    let limits = Limits {
        commands: NonZeroUsize::MIN,
        trace_events: 12,
    };
    let mut host = Headless::new(app, State::default(), limits)?;
    let initial = host.runtime().snapshot();
    let scheduled = host.submit(Command::Message(Message::Schedule))?;
    assert_eq!(
        host.submit(Command::Message(Message::NoOp)),
        Err(SubmitError::Full)
    );
    let first = step(&mut host)?;
    assert_eq!(first.receipt.command, scheduled);
    assert_eq!(first.receipt.outcome, Outcome::Applied);
    assert_eq!(value(&initial, &output)?, "0 at 0 ms");
    assert_eq!(value(&host.runtime().snapshot(), &output)?, "1 at 0 ms");
    let second = step(&mut host)?;
    let deferred = second.receipt.command;
    assert_eq!(deferred.sequence(), scheduled.sequence() + 1);
    assert_eq!(value(&host.runtime().snapshot(), &output)?, "2 at 0 ms");
    assert!(host.step()?.is_none());

    let trace: Vec<_> = host.runtime().trace().copied().collect();
    let publication = trace.iter().position(
        |event| matches!(event, TraceEvent::Published { command, .. } if *command == scheduled),
    );
    let admission = trace
        .iter()
        .position(|event| *event == TraceEvent::Admitted(deferred));
    assert!(matches!((publication, admission), (Some(before), Some(after)) if before < after));
    Ok(())
}

#[test]
fn virtual_clock_is_explicit_and_trace_retention_is_bounded() -> TestResult {
    let app = Counter::new()?;
    let output = app.output.clone();
    let mut host = Headless::new(
        app,
        State::default(),
        Limits {
            trace_events: 2,
            ..Limits::default()
        },
    )?;
    let initial = host.runtime().snapshot();
    host.submit(Command::Message(Message::ReadTime))?;
    assert_eq!(
        host.advance_by(Duration::from_millis(42))?,
        Duration::from_millis(42)
    );
    assert_eq!(host.runtime().snapshot().revision(), initial.revision());
    let result = step(&mut host)?;
    let trace: Vec<_> = host.runtime().trace().copied().collect();
    assert_eq!(value(&host.runtime().snapshot(), &output)?, "0 at 42 ms");
    // Retention is bounded: only the last two events survive, and the
    // terminal one is always the resolution of the dispatched command.
    assert_eq!(trace.len(), 2);
    assert_eq!(
        trace.last(),
        Some(&TraceEvent::Resolved {
            command: result.receipt.command,
            revision: result.receipt.revision
        })
    );
    Ok(())
}

#[test]
fn backward_clock_does_not_consume_queue_work() -> TestResult {
    let mut runtime = Runtime::new(Counter::new()?, State::default(), Limits::default())?;
    let now = Duration::from_secs(2);
    assert!(runtime.step(now)?.is_none());
    let id = runtime.submit(Command::Message(Message::ReadTime))?;
    assert!(matches!(
        runtime.step(Duration::ZERO),
        Err(DriveError::ClockReversed { previous, supplied: Duration::ZERO }) if previous == now
    ));
    assert_eq!(
        runtime.step(now)?.map(|turn| turn.receipt.command),
        Some(id)
    );
    Ok(())
}

#[test]
fn shutdown_cancels_pending_work_and_closes_admission() -> TestResult {
    let (mut host, _, output) = host()?;
    let queued = host.submit(Command::Message(Message::Increment))?;
    host.stop();
    assert_eq!(host.runtime().status(), &Status::Stopping);
    assert_eq!(
        host.submit(Command::Message(Message::NoOp)),
        Err(SubmitError::Closed(Status::Stopping))
    );
    let receipt = step(&mut host)?.receipt;
    assert_eq!(receipt.command, queued);
    assert_eq!(receipt.outcome, Outcome::Cancelled(CancelReason::Shutdown));
    assert_eq!(value(&host.runtime().snapshot(), &output)?, "0 at 0 ms");
    assert_eq!(host.runtime().status(), &Status::Stopped);
    assert!(host.step()?.is_none());
    Ok(())
}

#[test]
fn fault_preserves_last_snapshot_and_discards_deferred_work() -> TestResult {
    let (mut host, _, output) = host()?;
    let before = host.runtime().snapshot();
    let failing = host.submit(Command::Message(Message::FaultAfterScheduling))?;
    let pending = host.submit(Command::Message(Message::Increment))?;
    let failed = step(&mut host)?;
    assert_eq!(failed.receipt.command, failing);
    assert_eq!(
        failed.receipt.outcome,
        Outcome::Faulted(Fault::DuplicatePath(output))
    );
    assert!(failed.commit.is_none());
    assert_eq!(host.runtime().snapshot(), before);
    assert!(matches!(host.runtime().status(), Status::Faulted(_)));
    let cancelled = step(&mut host)?.receipt;
    assert_eq!(cancelled.command, pending);
    assert_eq!(
        cancelled.outcome,
        Outcome::Cancelled(CancelReason::RuntimeFault)
    );
    assert!(host.step()?.is_none());
    Ok(())
}

#[test]
fn settled_noop_keeps_the_current_revision() -> TestResult {
    let (mut host, _, _) = host()?;
    let before = host.runtime().snapshot();
    host.submit(Command::Message(Message::NoOp))?;
    let result = step(&mut host)?;
    assert_eq!(result.receipt.outcome, Outcome::NoChange);
    assert_eq!(result.receipt.revision, before.revision());
    assert!(result.commit.is_none());
    assert_eq!(host.runtime().snapshot(), before);
    Ok(())
}

#[test]
fn overflow_does_not_move_the_virtual_clock() -> TestResult {
    let (mut host, _, _) = host()?;
    assert_eq!(host.advance_by(Duration::MAX)?, Duration::MAX);
    assert!(host.advance_by(Duration::from_nanos(1)).is_err());
    assert_eq!(host.now(), Duration::MAX);
    Ok(())
}
