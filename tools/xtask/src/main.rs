//! Workspace and release checks for Faceta.

mod cli;
mod release;
mod workspace;

use std::{
    env,
    error::Error,
    io::{self, Write},
    process::ExitCode,
};

use cli::Invocation;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // The command still fails when stderr is unavailable.
            let _ = report_error(&mut io::stderr().lock(), &error);
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), RunError> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let invocation = Invocation::parse(&args)?;
    let version = workspace::verify()?;

    match invocation {
        Invocation::Verify => {}
        Invocation::VerifyTag(tag) => release::verify_tag(tag, &version)?,
        Invocation::Conformance => {
            let status = std::process::Command::new(env!("CARGO"))
                .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
                .args([
                    "run",
                    "--quiet",
                    "-p",
                    "faceta",
                    "--features",
                    "headless,inspect",
                    "--example",
                    "conformance",
                ])
                .status()?;
            if !status.success() {
                return Err(RunError::Conformance(status.code()));
            }
        }
    }

    writeln!(
        io::stdout().lock(),
        "Verified workspace crate boundaries and publication intent for faceta {version}"
    )?;
    Ok(())
}

fn report_error(output: &mut impl Write, error: &dyn Error) -> io::Result<()> {
    writeln!(output, "error: {error}")?;
    let mut source = error.source();
    while let Some(cause) = source {
        writeln!(output, "  caused by: {cause}")?;
        source = cause.source();
    }
    Ok(())
}

#[derive(Debug, thiserror::Error)]
enum RunError {
    #[error(transparent)]
    Usage(#[from] cli::UsageError),
    #[error(transparent)]
    Workspace(#[from] workspace::WorkspaceError),
    #[error(transparent)]
    Release(#[from] release::TagError),
    #[error("could not write the verification result")]
    Output(#[from] io::Error),
    #[error("conformance example exited with {0:?}")]
    Conformance(Option<i32>),
}
