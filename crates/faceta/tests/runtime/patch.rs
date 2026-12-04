//! Patch application against a reference rebuild.

use std::io;

use faceta::{
    core::{
        runtime::{Application, Change, Command, Limits, PatchError, Patched, Revision, Update},
        view::Node,
    },
    headless::{Headless, Probe, ProbeError},
};

use super::fixtures::TestResult;

struct Empty;

impl Application for Empty {
    type State = ();
    type Message = ();
    type Effect = ();

    fn view(&self, (): &()) -> Vec<Node<()>> {
        Vec::new()
    }

    fn update(&self, (): &mut (), (): (), _: &mut Update<'_, (), ()>) {}
}

fn patched(revision: Revision) -> Patched {
    Patched::new(revision, Vec::new())
}

#[test]
fn applied_patch_reproduces_the_published_projection() -> TestResult {
    let (mut host, _, _) = super::fixtures::host()?;
    let before = host.runtime().snapshot();
    let mut probe = Probe::new(before.clone());

    host.submit(Command::Message(super::fixtures::Message::Increment))?;
    let step = host
        .step()?
        .ok_or_else(|| io::Error::other("missing turn"))?;
    let commit = step
        .commit
        .ok_or_else(|| io::Error::other("missing commit"))?;

    assert!(!commit.patch().is_empty());
    assert_eq!(commit.patch().base(), before.revision());
    assert_eq!(commit.patch().revision(), commit.snapshot().revision());
    probe.apply(&commit)?;
    assert_eq!(probe.snapshot(), commit.snapshot().as_ref());
    Ok(())
}

#[test]
fn a_gap_is_reported_and_the_projection_is_kept() -> TestResult {
    let (mut host, _, _) = super::fixtures::host()?;
    let first = host.runtime().snapshot();
    let mut probe = Probe::new(first.clone());

    host.submit(Command::Message(super::fixtures::Message::Increment))?;
    host.step()?;
    host.submit(Command::Message(super::fixtures::Message::Increment))?;
    let second = host
        .step()?
        .ok_or_else(|| io::Error::other("missing turn"))?;
    let commit = second
        .commit
        .ok_or_else(|| io::Error::other("missing commit"))?;

    assert!(probe.apply(&commit).is_err());
    assert_eq!(probe.snapshot(), first.as_ref());
    Ok(())
}

#[test]
fn wrong_base_is_rejected_without_mixing_revisions() -> TestResult {
    let runtime = {
        let host = Headless::new(Empty, (), Limits::default())?;
        host.runtime().snapshot().runtime_id()
    };
    let base = Revision::for_test(runtime, 1);
    let next = Revision::for_test(runtime, 2);
    let patch = faceta::core::runtime::Patch::new(base, next, Vec::new());
    let mut projection = patched(Revision::for_test(runtime, 0));
    assert_eq!(
        projection.apply(&patch),
        Err(PatchError::WrongBase {
            expected: base,
            actual: Revision::for_test(runtime, 0),
        })
    );
    assert_eq!(projection.revision(), Revision::for_test(runtime, 0));
    Ok(())
}

#[test]
fn diff_is_empty_for_equal_projections() -> TestResult {
    let (host, _, _) = super::fixtures::host()?;
    let nodes = host.runtime().snapshot().nodes().to_vec();
    assert!(faceta::core::runtime::diff(&nodes, &nodes).is_empty());
    Ok(())
}

#[test]
fn diff_reports_moves_instead_of_replacements() -> TestResult {
    let (mut host, _, _) = super::fixtures::host()?;
    host.submit(Command::Message(super::fixtures::Message::Reverse))?;
    let step = host
        .step()?
        .ok_or_else(|| io::Error::other("missing turn"))?;
    let commit = step
        .commit
        .ok_or_else(|| io::Error::other("missing commit"))?;
    let changes = commit.patch().changes();
    let has_remove_or_insert = changes
        .iter()
        .any(|change| matches!(change, Change::Remove { .. } | Change::Insert { .. }));
    let has_move = changes
        .iter()
        .any(|change| matches!(change, Change::Move { .. }));
    assert!(has_move, "a reorder should be expressed as moves");
    assert!(
        !has_remove_or_insert,
        "compatible rows must not be replaced"
    );
    Ok(())
}

#[test]
fn probe_rejects_a_foreign_commit() -> TestResult {
    let (mut host, _, _) = super::fixtures::host()?;
    let (mut other, _, _) = super::fixtures::host()?;
    let mut probe = Probe::new(host.runtime().snapshot());
    other.submit(Command::Message(super::fixtures::Message::Increment))?;
    let step = other
        .step()?
        .ok_or_else(|| io::Error::other("missing turn"))?;
    let commit = step
        .commit
        .ok_or_else(|| io::Error::other("missing commit"))?;
    assert_eq!(probe.apply(&commit), Err(ProbeError::ForeignRuntime));
    host.submit(Command::Message(super::fixtures::Message::Increment))?;
    host.step()?;
    Ok(())
}
