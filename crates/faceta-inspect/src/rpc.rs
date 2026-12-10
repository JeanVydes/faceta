//! JSON-RPC envelope types shared by the encoder and decoder.
//!
//! One typed definition owns each wire shape. The version is a field of the
//! envelope, not of the Rust API, so the schema can evolve independently.

/// The protocol version this codec speaks.
pub const VERSION: &str = "1";

/// A JSON-RPC request identifier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Id {
    /// Numeric identifier.
    Number(u64),
    /// String identifier.
    Text(u64),
}

/// A method name and its parameters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    /// Correlates the response with this request.
    pub id: Id,
    /// Method name, such as `inspect/snapshot`.
    pub method: String,
    /// Typed parameters for the method.
    pub params: Params,
}

/// Typed parameters for one method.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Params {
    /// No parameters.
    #[default]
    None,
    /// A path selector.
    Path(String),
    /// A page of the tree.
    Page {
        /// Stable offset.
        offset: usize,
        /// Maximum entries.
        limit: usize,
    },
    /// A semantic action against a retained node.
    Action {
        /// Canonical selector.
        path: String,
        /// Action name.
        action: String,
    },
}

/// A successful result payload.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ResultValue {
    /// A revision number.
    Revision(u64),
    /// One text value.
    Text(String),
    /// A list of node summaries in tree order.
    Nodes(Vec<NodeSummary>),
    /// An acknowledged action.
    Applied {
        /// Revision after the action.
        revision: u64,
    },
    /// The server negotiated this capability set.
    Capabilities(Vec<String>),
}

/// One node summary on the wire.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodeSummary {
    /// Canonical semantic path.
    pub path: String,
    /// Namespaced role, such as `faceta.button`.
    pub role: String,
    /// Accessible name.
    pub name: String,
    /// Advertised action names.
    pub actions: Vec<String>,
}

/// A typed protocol error.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum RpcError {
    /// Malformed JSON.
    #[error("parse error")]
    Parse,
    /// The envelope did not match the schema.
    #[error("invalid request")]
    InvalidRequest,
    /// The method does not exist.
    #[error("method not found: {0}")]
    MethodNotFound(String),
    /// Parameters had the wrong shape.
    #[error("invalid parameters")]
    InvalidParams,
    /// The session is not authorized for the operation.
    #[error("permission denied")]
    PermissionDenied,
    /// The version was not supported.
    #[error("unsupported version {0}")]
    UnsupportedVersion(String),
    /// The request expired before it was admitted, so it had no effect.
    #[error("request expired")]
    Expired,
    /// The operation identifier was reused for a different request.
    #[error("operation identifier already names a different request")]
    OperationConflict,
    /// The server failed internally.
    #[error("internal error: {0}")]
    Internal(String),
}

impl RpcError {
    /// Returns the JSON-RPC error code for this error.
    pub const fn code(&self) -> i32 {
        match self {
            Self::Parse => -32700,
            Self::InvalidRequest => -32600,
            Self::MethodNotFound(_) => -32601,
            Self::InvalidParams => -32602,
            Self::PermissionDenied => -32003,
            Self::UnsupportedVersion(_) => -32004,
            Self::Expired => -32005,
            Self::OperationConflict => -32006,
            Self::Internal(_) => -32603,
        }
    }
}

/// A decoded envelope.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    /// A request awaiting a response.
    Request(Request),
    /// A response to an earlier request.
    Response {
        /// Identifier of the originating request.
        id: Id,
        /// Result or error.
        outcome: Outcome,
    },
    /// A notification that expects no response.
    Notification {
        /// Method name.
        method: String,
        /// Typed parameters.
        params: Params,
    },
}

/// The outcome of one request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Successful result.
    Ok(ResultValue),
    /// Typed failure.
    Err(RpcError),
}
