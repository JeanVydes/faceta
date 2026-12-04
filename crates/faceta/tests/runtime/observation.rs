use std::io;

use faceta::{
    core::{
        identity::SemanticPath,
        runtime::{Application, Command, Limits, Outcome, Rejection, Update},
        view::{Action, Node, SemanticRole, Semantics},
    },
    headless::{Headless, Probe, ProbeError},
    inspect::Target,
};

use super::fixtures::{COUNTER, Message, TestResult, apply, host, step, value};

#[test]
fn inspector_targets_a_revision_and_uses_the_runtime_dispatcher() -> TestResult {
    let (mut host, path, output) = host()?;
    let before = host.runtime().snapshot();
    let target = Target::find(&before, &path).ok_or_else(|| io::Error::other("missing target"))?;
    assert_eq!(
        target.node().semantics().map(|semantics| semantics.role()),
        Some(COUNTER)
    );
    assert_eq!(
        target
            .node()
            .semantics()
            .map(|semantics| semantics.actions()),
        Some(&[Action::Activate][..])
    );

    let request = target.request(Action::Activate);
    apply(&mut host, Command::Action(request.clone()))?;
    let after = host.runtime().snapshot();
    assert_eq!(
        after.revision().sequence(),
        before.revision().sequence() + 1
    );
    assert_eq!(value(&before, &output)?, "0 at 0 ms");
    assert_eq!(value(&after, &output)?, "1 at 0 ms");
    host.submit(Command::Action(request))?;
    assert_eq!(
        step(&mut host)?.receipt.outcome,
        Outcome::Rejected(Rejection::RevisionConflict {
            expected: before.revision(),
            actual: after.revision(),
        })
    );
    assert_eq!(host.runtime().snapshot(), after);
    Ok(())
}

#[test]
fn probe_recovers_from_a_skipped_commit_and_rejects_foreign_snapshots() -> TestResult {
    let (mut host, _, _) = host()?;
    let first = host.runtime().snapshot();
    let mut probe = Probe::new(first.clone());
    let _skipped = apply(&mut host, Command::Message(Message::Increment))?;
    let result = apply(&mut host, Command::Message(Message::Increment))?;
    let commit = result
        .commit
        .ok_or_else(|| io::Error::other("missing commit"))?;
    assert_eq!(
        probe.apply(&commit),
        Err(ProbeError::MissingBase {
            expected: first.revision(),
            received: commit.base()
        })
    );
    assert_eq!(probe.snapshot(), first.as_ref());
    probe.resync(commit.snapshot().clone())?;
    assert_eq!(probe.snapshot(), host.runtime().snapshot().as_ref());
    assert_eq!(probe.resync(first), Err(ProbeError::OlderSnapshot));

    let foreign = Headless::new(Indicator(key("custom")?), false, Limits::default())?;
    assert_eq!(
        probe.resync(foreign.runtime().snapshot()),
        Err(ProbeError::ForeignRuntime)
    );
    Ok(())
}

fn key(value: &str) -> Result<faceta::core::identity::NodeKey, io::Error> {
    value
        .parse()
        .map_err(|_| io::Error::other(format!("invalid node key {value:?}")))
}

struct Indicator(faceta::core::identity::NodeKey);

impl Application for Indicator {
    type State = bool;
    type Message = ();
    type Effect = ();

    fn view(&self, state: &bool) -> Vec<Node<()>> {
        let role = SemanticRole::new("fixture", "indicator");
        let name = if *state { "On" } else { "Off" };
        vec![
            Node::new(self.0.clone())
                .semantics(Semantics::new(role, name).bind(Action::Activate, || ())),
        ]
    }

    fn update(&self, state: &mut bool, (): (), _: &mut Update<'_, ()>) {
        *state = !*state;
    }
}

#[test]
fn a_custom_role_dispatches_without_registration_in_core() -> TestResult {
    let path: SemanticPath = "/custom".parse()?;
    let mut host = Headless::new(Indicator(key("custom")?), false, Limits::default())?;
    let before = host.runtime().snapshot();
    let target =
        Target::find(&before, &path).ok_or_else(|| io::Error::other("missing custom control"))?;
    assert_eq!(
        target.node().semantics().map(|semantics| semantics.role()),
        Some(SemanticRole::new("fixture", "indicator"))
    );
    host.submit(Command::Action(target.request(Action::Activate)))?;
    let step = host
        .step()?
        .ok_or_else(|| io::Error::other("missing custom action outcome"))?;
    assert_eq!(step.receipt.outcome, Outcome::Applied);
    assert_eq!(value(&host.runtime().snapshot(), &path)?, "On");
    Ok(())
}
