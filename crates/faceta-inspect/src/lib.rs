//! Revision-scoped control queries, subscriptions, and replay for Faceta.

mod client;
mod codec;
mod cursor;
mod inspector;
mod query;
mod replay;
mod rpc;
mod server;
mod subscription;
mod transport;

pub use client::Client;
pub use codec::{decode, encode};
pub use cursor::{Cursor, Resume, resume};
pub use inspector::{Options, summary, tree};
pub use query::{Fields, Projected, Target, Tree};
pub use replay::{RecordedCommand, Recording, Replay, ReplayError, ReplayedTurn, replay};
pub use rpc::{Id, Message, NodeSummary, Outcome, Params, Request, ResultValue, RpcError, VERSION};
pub use server::{Capability, Host, Receipt, Reconnect, ResyncReason, Session, SessionLimits};
pub use subscription::{Event, Subscription};
#[cfg(unix)]
pub use transport::LocalIpc;
pub use transport::{LOCAL_IPC, MemoryTransport, NAMED_PIPE, Transport};
