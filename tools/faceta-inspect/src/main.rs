//! A narrow control client for the inspection API.
//!
//! The CLI holds no application logic of its own: every operation is encoded
//! as an ordinary inspection request and answered by the server, so it has
//! exactly the authority a programmatic client has. It reads newline-framed
//! JSON-RPC from a Unix socket (or stdin/stdout) and prints JSON suitable for
//! an automated agent.

mod command;
mod connect;
mod output;

use std::{error::Error, process::ExitCode};

use command::Invocation;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // A closed stdout still means the command failed.
            let _ = output::report(error.as_ref());
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let invocation = Invocation::parse(&args)?;
    let mut link = connect::open(invocation.endpoint())?;
    for request in invocation.requests() {
        let frame = faceta_inspect::encode(&request);
        link.send(&frame)?;
        match link.receive()? {
            Some(reply) => output::reply(&reply)?,
            None => return Err(Box::new(connect::Closed)),
        }
    }
    Ok(())
}
