//! Command-line arguments accepted by the workspace tool.

use std::ffi::OsString;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Invocation<'a> {
    Verify,
    VerifyTag(&'a str),
    /// Run the headless conformance example and print its output.
    Conformance,
}

impl<'a> Invocation<'a> {
    pub(super) fn parse(args: &'a [OsString]) -> Result<Self, UsageError> {
        match args {
            [command] if command == "verify" => Ok(Self::Verify),
            [command] if command == "conformance" => Ok(Self::Conformance),
            [command, tag] if command == "verify-tag" => {
                tag.to_str().map(Self::VerifyTag).ok_or(UsageError)
            }
            _ => Err(UsageError),
        }
    }
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("usage: cargo xtask verify | cargo xtask verify-tag <tag> | cargo xtask conformance")]
pub(super) struct UsageError;

#[cfg(test)]
#[path = "../tests/cli/arguments.rs"]
mod tests;
