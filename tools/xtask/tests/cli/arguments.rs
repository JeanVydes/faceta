use super::{Invocation, UsageError};

#[test]
fn parses_workspace_and_release_commands() {
    assert_eq!(
        Invocation::parse(&["verify".into()]),
        Ok(Invocation::Verify)
    );
    assert_eq!(
        Invocation::parse(&["verify-tag".into(), "v0.1.0".into()]),
        Ok(Invocation::VerifyTag("v0.1.0"))
    );
}

#[test]
fn parses_the_conformance_command() {
    assert_eq!(
        Invocation::parse(&["conformance".into()]),
        Ok(Invocation::Conformance)
    );
}

#[test]
fn rejects_unknown_commands_and_incorrect_arity() {
    assert_eq!(Invocation::parse(&["publish".into()]), Err(UsageError));
    assert_eq!(Invocation::parse(&["verify-tag".into()]), Err(UsageError));
    assert_eq!(
        Invocation::parse(&["verify".into(), "extra".into()]),
        Err(UsageError)
    );
}
