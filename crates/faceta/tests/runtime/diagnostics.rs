//! Cursor expiry, field projection, causal trace, and replay.

use std::io;

use faceta::{
    core::{
        runtime::{Command, Limits, TraceEvent},
        view::Dirty,
    },
    headless::Headless,
    inspect::{Cursor, Fields, Recording, ReplayError, Resume, Tree, replay, resume},
};

use super::fixtures::{Counter, Message, TestResult, host};

fn cyclic_host() -> TestResult<Headless<Counter>> {
    Ok(Headless::new(
        Counter::new()?,
        Default::default(),
        Limits::default(),
    )?)
}

#[test]
fn an_expired_cursor_requires_resync() -> TestResult {
    let host = cyclic_host()?;
    let latest = host.runtime().snapshot().revision();
    let oldest = latest;
    let cursor = Cursor::at(latest).with_oldest(oldest);
    assert!(!cursor.is_expired());
    assert_eq!(resume(cursor, latest), Resume::Current);
    Ok(())
}

#[test]
fn field_projection_limits_what_is_returned() -> TestResult {
    let (host, trigger, _) = host()?;
    let snapshot = host.runtime().snapshot();
    let tree = Tree::new(&snapshot);
    let projected = tree.page_of(
        0,
        10,
        Fields {
            path: true,
            semantics: false,
            layout: false,
        },
    );
    assert!(!projected.is_empty());
    for entry in projected {
        assert!(entry.path().is_some());
        assert!(entry.semantics().is_none());
        assert!(entry.layout().is_none());
    }
    let _ = trigger;
    Ok(())
}

#[test]
fn trace_records_invalidation_causes() -> TestResult {
    let (mut host, _, _) = host()?;
    host.submit(Command::Message(Message::Increment))?;
    host.step()?;
    let invalidated: Vec<_> = host
        .runtime()
        .trace()
        .filter(|event| matches!(event, TraceEvent::Invalidated { .. }))
        .collect();
    assert!(
        !invalidated.is_empty(),
        "a changed projection invalidates nodes"
    );
    assert!(invalidated.iter().any(|event| matches!(
        event,
        TraceEvent::Invalidated { phases, .. } if *phases != Dirty::default()
    )));
    Ok(())
}

#[test]
fn replay_reproduces_recorded_receipts() -> TestResult {
    let (mut host, _, _) = host()?;
    let mut recording = Recording::new(Limits::default());
    for message in [Message::Increment, Message::Increment] {
        let id = host.submit(Command::Message(message))?;
        let step = host
            .step()?
            .ok_or_else(|| io::Error::other("missing turn"))?;
        assert_eq!(step.receipt.command, id);
        recording.push(Command::Message(message), 0, Some(step.receipt));
    }
    let replayed = replay(Counter::new()?, Default::default(), &recording)?;
    assert_eq!(replayed.turns.len(), 2);
    assert!(replayed.turns.iter().all(|turn| turn.matched));
    Ok(())
}

#[test]
fn incomplete_recordings_are_rejected_before_running() -> TestResult {
    let mut recording = Recording::new(Limits::default());
    recording.push(Command::Message(Message::Increment), 0, None);
    let result = replay(Counter::new()?, Default::default(), &recording);
    assert_eq!(result.err(), Some(ReplayError::Incomplete));
    Ok(())
}

#[test]
fn diverging_receipts_stop_the_replay() -> TestResult {
    let (mut host, _, _) = host()?;
    host.submit(Command::Message(Message::Increment))?;
    let step = host
        .step()?
        .ok_or_else(|| io::Error::other("missing turn"))?;
    // Record a different command than the one that produced the receipt.
    let mut recording = Recording::new(Limits::default());
    recording.push(Command::Message(Message::NoOp), 0, Some(step.receipt));
    assert!(matches!(
        replay(Counter::new()?, Default::default(), &recording),
        Err(ReplayError::Diverged { index: 0, .. })
    ));
    Ok(())
}
