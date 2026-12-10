//! Command-line vocabulary, mapped one-to-one onto inspection requests.

use faceta_inspect::{Id, Message, Params, Request};

/// What the user asked the client to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invocation {
    endpoint: String,
    requests: Vec<Request>,
}

/// The command line could not be understood.
#[derive(Debug, thiserror::Error)]
pub enum UsageError {
    /// No action was given.
    #[error(
        "usage: faceta-inspect <action> [--socket PATH]\n  actions: capabilities, snapshot, tree [--offset N --limit N], node <path>, activate <path>, subscribe, resume <revision>"
    )]
    Missing,
    /// The action is not part of the protocol.
    #[error("unknown action {0}")]
    Unknown(String),
    /// An argument the action requires was absent.
    #[error("{0} requires {1}")]
    MissingArgument(&'static str, &'static str),
    /// An argument could not be parsed.
    #[error("{0} is not a valid {1}")]
    Invalid(String, &'static str),
}

impl Invocation {
    /// Parses arguments after the program name.
    ///
    /// `--socket PATH` selects the endpoint and may appear anywhere; it
    /// defaults to `FACETA_INSPECT_SOCKET` or stdin/stdout.
    ///
    /// # Errors
    ///
    /// Returns a usage error for an unknown action, a missing argument or an
    /// unparsable number.
    pub fn parse(args: &[String]) -> Result<Self, UsageError> {
        let mut endpoint = std::env::var("FACETA_INSPECT_SOCKET").unwrap_or_default();
        let mut positional = Vec::new();
        let mut rest = args.iter();
        while let Some(arg) = rest.next() {
            if arg == "--socket" {
                endpoint = rest
                    .next()
                    .cloned()
                    .ok_or(UsageError::MissingArgument("--socket", "a path"))?;
            } else {
                positional.push(arg.clone());
            }
        }
        let (action, operands) = positional.split_first().ok_or(UsageError::Missing)?;
        let mut requests = Vec::new();
        let id = Id::Number(1);
        let request = |method: &str, params: Params| Request {
            id,
            method: method.to_owned(),
            params,
        };
        match action.as_str() {
            "capabilities" => requests.push(request("inspect/capabilities", Params::None)),
            "snapshot" => requests.push(request("inspect/snapshot", Params::None)),
            "tree" => requests.push(request("inspect/tree", page(operands)?)),
            "node" => requests.push(request(
                "inspect/tree",
                Params::Path(one(operands, "a path")?),
            )),
            "activate" => requests.push(request(
                "inspect/action",
                Params::Action {
                    path: one(operands, "a path")?,
                    action: "activate".to_owned(),
                },
            )),
            "subscribe" => requests.push(request("inspect/subscribe", Params::None)),
            "resume" => {
                let text = one(operands, "a revision")?;
                let sequence: usize = text
                    .parse()
                    .map_err(|_| UsageError::Invalid(text.clone(), "revision"))?;
                requests.push(request(
                    "inspect/resume",
                    Params::Page {
                        offset: sequence,
                        limit: 0,
                    },
                ));
            }
            other => return Err(UsageError::Unknown(other.to_owned())),
        }
        Ok(Self { endpoint, requests })
    }

    /// Returns the configured endpoint, empty for stdin/stdout.
    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }

    /// Returns the requests to send, in order.
    pub fn requests(&self) -> impl Iterator<Item = Message> + '_ {
        self.requests.iter().cloned().map(Message::Request)
    }
}

fn one(operands: &[String], what: &'static str) -> Result<String, UsageError> {
    operands
        .first()
        .cloned()
        .ok_or(UsageError::MissingArgument("the action", what))
}

fn page(operands: &[String]) -> Result<Params, UsageError> {
    if operands.is_empty() {
        return Ok(Params::None);
    }
    let text = operands
        .first()
        .ok_or(UsageError::MissingArgument("tree", "an offset"))?;
    let offset: usize = text
        .parse()
        .map_err(|_| UsageError::Invalid(text.clone(), "offset"))?;
    let limit: usize = operands.get(1).map_or(Ok(64), |value| {
        value
            .parse()
            .map_err(|_| UsageError::Invalid(value.clone(), "limit"))
    })?;
    Ok(Params::Page { offset, limit })
}
