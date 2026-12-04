//! Adversarial and recovery scenarios.
//!
//! Each case drives the real runtime into an uncomfortable state and checks
//! that it recovers with a typed outcome instead of a panic or a lost
//! revision: stale handles, rapid reordering, an active composition, shutdown
//! with queued work, subscriber saturation, resynchronization, and cache
//! eviction.

use std::{io, sync::Arc};

use faceta::{
    core::{
        interaction::Focus,
        runtime::{ActionRequest, CancelReason, Command, Limits, Outcome, Patched, Rejection},
        text::{Document, Editor, Preedit},
        view::Action,
    },
    headless::Headless,
    inspect::{Cursor, Event, Recording, ReplayError, Resume, Subscription, replay, resume},
};

use super::fixtures::{Counter, Message, Mode, TestResult, host};

#[test]
fn stale_handle_is_rejected_after_rapid_reordering() -> TestResult {
    let (mut host, path, _) = host()?;
    let stale = host
        .runtime()
        .snapshot()
        .find(&path)
        .ok_or_else(|| io::Error::other("missing trigger"))?
        .id();
    for _ in 0..8 {
        host.submit(Command::Message(Message::Reverse))?;
        host.step()?;
    }
    // The node survives reordering, so its handle stays valid.
    let current = host
        .runtime()
        .snapshot()
        .find(&path)
        .ok_or_else(|| io::Error::other("trigger disappeared"))?
        .id();
    assert_eq!(current, stale);

    host.submit(Command::Message(Message::SetMode(Mode::Removed)))?;
    host.step()?;
    host.submit(Command::Action(ActionRequest::new(stale, Action::Activate)))?;
    assert_eq!(
        super::fixtures::step(&mut host)?.receipt.outcome,
        Outcome::Rejected(Rejection::StaleTarget)
    );
    Ok(())
}

#[test]
fn active_composition_survives_focus_loss() -> TestResult {
    let mut document = Document::new("ab");
    document.select(1..1)?;
    let mut preedit = Preedit::start(&document, 1);
    preedit.update("に");
    // Losing focus cancels the session and keeps the confirmed text.
    preedit.cancel();
    assert_eq!(document.text(), "ab");
    assert_eq!(document.revision(), 0);

    // A late commit from a session whose range no longer fits is stale.
    document.select(1..2)?;
    let stale = Preedit::start(&document, 2);
    document.replace_all("");
    assert!(stale.commit(&mut document).is_err());
    Ok(())
}

#[test]
fn shutdown_with_queued_work_drains_every_receipt() -> TestResult {
    let (mut host, _, _) = host()?;
    let first = host.submit(Command::Message(Message::Increment))?;
    let second = host.submit(Command::Message(Message::Increment))?;
    host.stop();
    let mut seen = Vec::new();
    while let Some(step) = host.step()? {
        seen.push(step.receipt.command);
        assert!(matches!(
            step.receipt.outcome,
            Outcome::Cancelled(CancelReason::Shutdown)
        ));
    }
    assert_eq!(seen, vec![first, second]);
    Ok(())
}

#[test]
fn subscriber_saturation_then_resync_keeps_reading() -> TestResult {
    let (host, _, _) = host()?;
    let baseline = host.runtime().snapshot();
    let mut subscription = Subscription::new(baseline.revision(), 1);
    for _ in 0..5 {
        subscription.offer(Event {
            revision: baseline.revision(),
            snapshot: Arc::clone(&baseline),
        });
    }
    assert!(subscription.is_lagging());
    assert!(subscription.next_event().is_none());
    subscription.resync(Arc::clone(&baseline));
    assert!(!subscription.is_lagging());
    assert!(subscription.next_event().is_some());
    Ok(())
}

#[test]
fn cursor_resumes_after_a_gap_or_requires_a_snapshot() -> TestResult {
    let (host, _, _) = host()?;
    let latest = host.runtime().snapshot().revision();
    assert_eq!(resume(Cursor::at(latest), latest), Resume::Current);
    let expired = Cursor::at(latest).with_oldest(faceta::core::runtime::Revision::for_test(
        latest.runtime_id(),
        99,
    ));
    assert!(expired.is_expired());
    assert!(matches!(resume(expired, latest), Resume::Resync { .. }));
    Ok(())
}

#[test]
fn patch_application_survives_a_rejected_base() -> TestResult {
    let (mut host, _, _) = host()?;
    let first = host.runtime().snapshot();
    let mut patched = Patched::new(first.revision(), first.nodes().to_vec());
    host.submit(Command::Message(Message::Increment))?;
    let step = host
        .step()?
        .ok_or_else(|| io::Error::other("missing turn"))?;
    let Some(commit) = step.commit else {
        return Err("expected a commit".into());
    };
    patched.apply(commit.patch())?;
    let repeated = patched.apply(commit.patch());
    assert!(matches!(
        repeated,
        Err(faceta::core::runtime::PatchError::WrongBase { .. })
    ));
    Ok(())
}

#[test]
fn an_incomplete_recording_never_replays() -> TestResult {
    let mut recording: Recording<Message> = Recording::new(Limits::default());
    recording.push(Command::Message(Message::NoOp), 0, None);
    assert_eq!(
        replay(Counter::new()?, Default::default(), &recording).err(),
        Some(ReplayError::Incomplete)
    );
    Ok(())
}

#[test]
fn focus_and_capture_are_released_when_their_owner_goes_away() -> TestResult {
    let host = Headless::new(Counter::new()?, Default::default(), Limits::default())?;
    let runtime = host.runtime().snapshot().runtime_id();
    let target = faceta::core::identity::NodeId::for_test(runtime, 3, 0);
    let mut focus = Focus::new();
    focus.admit_root(target);
    focus.focus(target)?;
    focus.begin_capture(target, faceta::core::interaction::CaptureKind::Pointer)?;
    focus.retain_live(|_| false);
    assert_eq!(focus.focused(), None);
    assert_eq!(focus.current_capture(), None);
    Ok(())
}

#[test]
fn a_read_only_editor_rejects_edits_but_keeps_its_document() {
    let mut editor = Editor::new(Document::new("fixed"));
    editor.set_read_only(true);
    assert!(editor.apply(faceta::core::text::Edit::Insert('x')).is_err());
    assert_eq!(editor.document().text(), "fixed");
}
