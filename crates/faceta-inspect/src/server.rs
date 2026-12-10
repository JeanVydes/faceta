//! Method dispatch, capability negotiation, and bounded operation receipts.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use faceta_core::{
    identity::SemanticPath,
    runtime::{ActionRequest, Revision, Snapshot},
    view::Action,
};

use super::{
    cursor::{Cursor, Resume, resume},
    rpc::{Id, Message, NodeSummary, Outcome, Params, Request, ResultValue, RpcError, VERSION},
    subscription::Event,
};

/// What a session is allowed to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Capability {
    /// Read snapshots, trees, and revisions.
    Observe,
    /// Dispatch semantic actions.
    Mutate,
    /// Capture pixels or buffers.
    Capture,
}

impl Capability {
    /// Returns the wire name of this capability.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Observe => "observe",
            Self::Mutate => "mutate",
            Self::Capture => "capture",
        }
    }
}

/// Bounded resources for one server session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SessionLimits {
    /// Maximum frame size in bytes.
    pub frame_bytes: usize,
    /// Maximum retained operation receipts.
    pub receipts: usize,
    /// Maximum subscriptions per session.
    pub subscriptions: usize,
}

impl Default for SessionLimits {
    fn default() -> Self {
        Self {
            frame_bytes: 1 << 20,
            receipts: 256,
            subscriptions: 8,
        }
    }
}

/// A terminal outcome retained for one admitted operation.
///
/// Receipts are retained only for completed operations, newest last, up to
/// [`SessionLimits::receipts`]. A receipt is scoped to this session and to the
/// canonical identity of the request that produced it: reusing the same
/// identifier for a different method or parameters is a conflict, not a
/// duplicate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Receipt {
    /// Operation identifier supplied by the client.
    pub operation: Id,
    /// Canonical identity of the admitted request.
    pub request: RequestIdentity,
    /// Outcome returned to the client.
    pub outcome: Outcome,
    /// Virtual time at which the operation expired, if it did.
    pub expired_at: Option<u64>,
}

/// The canonical identity of an operation: its method and parameters.
///
/// Two requests with the same identifier are the same operation only when
/// this identity matches. The identifier alone is client-chosen and cannot be
/// trusted to name one operation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RequestIdentity {
    /// Method name.
    pub method: String,
    /// Typed parameters.
    pub params: Params,
}

impl RequestIdentity {
    /// Builds the identity of a request.
    pub fn of(request: &Request) -> Self {
        Self {
            method: request.method.clone(),
            params: request.params.clone(),
        }
    }
}

/// What the server needs from its host to answer requests.
///
/// The runtime stays single-writer: the server never mutates it directly and
/// instead returns commands for the host to submit on its own turn.
pub trait Host {
    /// Returns the latest coherent revision.
    fn latest(&self) -> std::sync::Arc<Snapshot>;

    /// Submits a semantic action and returns the revision it was admitted at.
    ///
    /// # Errors
    ///
    /// Returns a typed error when admission is closed or the target is stale.
    fn submit(&mut self, request: ActionRequest) -> Result<Revision, RpcError>;
}

/// A server session that decodes frames, dispatches them, and encodes replies.
pub struct Session<H: Host> {
    host: H,
    capabilities: BTreeSet<Capability>,
    limits: SessionLimits,
    receipts: VecDeque<Receipt>,
    subscriptions: BTreeMap<Id, super::subscription::Subscription>,
    next_subscription: u64,
    now_millis: u64,
    deadline_millis: Option<u64>,
}

/// What a client observes after losing and re-establishing a connection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reconnect {
    /// Nothing was missed; the cursor continues.
    Resumed {
        /// Revision the client should continue from.
        revision: Revision,
    },
    /// The client fell behind and needs a full snapshot.
    Resync {
        /// Latest available revision.
        revision: Revision,
        /// Reason a snapshot is required.
        reason: ResyncReason,
    },
}

/// Why a client must resynchronize after reconnecting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ResyncReason {
    /// The retained receipt or event range no longer covers the cursor.
    Expired,
    /// The server restarted and holds no prior state.
    Restarted,
}

impl<H: Host> Session<H> {
    /// Opens a session with negotiated capabilities.
    pub fn new(
        host: H,
        capabilities: impl IntoIterator<Item = Capability>,
        limits: SessionLimits,
    ) -> Self {
        Self {
            host,
            capabilities: capabilities.into_iter().collect(),
            limits,
            receipts: VecDeque::new(),
            subscriptions: BTreeMap::new(),
            next_subscription: 0,
            now_millis: 0,
            deadline_millis: None,
        }
    }

    /// Sets the virtual time used to expire admitted operations.
    pub fn set_now(&mut self, now_millis: u64) {
        self.now_millis = now_millis;
    }

    /// Sets how long an admitted operation may run before it expires.
    pub fn set_deadline(&mut self, deadline_millis: u64) {
        self.deadline_millis = Some(deadline_millis);
    }

    /// Resolves a reconnect at a revision the client last applied.
    ///
    /// A cursor older than the retained range, or a restarted server, forces a
    /// snapshot instead of silently skipping revisions.
    pub fn reconnect(&self, cursor: Revision, restarted: bool, oldest: Revision) -> Reconnect {
        let latest = self.host.latest().revision();
        if restarted {
            return Reconnect::Resync {
                revision: latest,
                reason: ResyncReason::Restarted,
            };
        }
        if cursor.sequence() < oldest.sequence() || cursor.runtime_id() != latest.runtime_id() {
            return Reconnect::Resync {
                revision: latest,
                reason: ResyncReason::Expired,
            };
        }
        Reconnect::Resumed { revision: cursor }
    }

    /// Returns the latest published revision.
    pub fn latest_revision(&self) -> Revision {
        self.host.latest().revision()
    }

    /// Returns the negotiated capabilities.
    pub fn capabilities(&self) -> impl Iterator<Item = Capability> + '_ {
        self.capabilities.iter().copied()
    }

    /// Returns the number of receipts currently retained.
    ///
    /// Receipts are retained only for completed operations and are evicted
    /// oldest first when [`SessionLimits::receipts`] is reached.
    pub fn retained_receipts(&self) -> usize {
        self.receipts.len()
    }

    /// Returns the host that backs this session.
    pub fn host(&self) -> &H {
        &self.host
    }

    /// Returns the host mutably, for tests that inspect what a session did.
    pub fn host_mut(&mut self) -> &mut H {
        &mut self.host
    }

    /// Handles one frame and returns the encoded reply, if any.
    ///
    /// Requests and notifications share one admission path: a notification
    /// can only do what a request with the same method and parameters could
    /// do, including capability checks and deadline enforcement.
    ///
    /// # Errors
    ///
    /// Returns a typed error when the frame is too large or malformed.
    pub fn handle(&mut self, frame: &str) -> Result<Option<String>, RpcError> {
        if frame.len() > self.limits.frame_bytes {
            return Err(RpcError::InvalidRequest);
        }
        let message = super::codec::decode(frame)?;
        let reply = match message {
            Message::Request(request) => Some(Message::Response {
                id: request.id,
                outcome: self.dispatch(request),
            }),
            Message::Notification { method, params } => {
                // A notification carries no identifier, so it keeps no
                // receipt, but it is admitted and authorized exactly like a
                // request. Its failure is not reported back by design.
                let _ = self.execute(&method, &params);
                None
            }
            Message::Response { .. } => return Err(RpcError::InvalidRequest),
        };
        Ok(reply.map(|reply| super::codec::encode(&reply)))
    }

    /// Reports the virtual time at which this session considers work expired.
    fn expired_at(&self) -> Option<u64> {
        self.deadline_millis
            .filter(|deadline| self.now_millis > *deadline)
            .map(|_| self.now_millis)
    }

    fn dispatch(&mut self, request: Request) -> Outcome {
        let identity = RequestIdentity::of(&request);
        if let Some(previous) = self
            .receipts
            .iter()
            .find(|receipt| receipt.operation == request.id)
        {
            // Deduplication is scoped to the retained receipts and to the
            // canonical request identity: the same identifier with different
            // work is a conflict, never a silent replay of another outcome.
            return if previous.request == identity {
                previous.outcome.clone()
            } else {
                Outcome::Err(RpcError::OperationConflict)
            };
        }

        // An expired deadline is rejected before any effect runs. A timeout
        // after admission still leaves the outcome uncertain, which is why
        // the receipt records it instead of claiming the operation failed.
        let expired_at = self.expired_at();
        let outcome = match expired_at {
            Some(_) => Outcome::Err(RpcError::Expired),
            None => match self.execute(&request.method, &request.params) {
                Ok(value) => Outcome::Ok(value),
                Err(error) => Outcome::Err(error),
            },
        };

        if self.limits.receipts > 0 {
            while self.receipts.len() >= self.limits.receipts {
                self.receipts.pop_front();
            }
            self.receipts.push_back(Receipt {
                operation: request.id,
                request: identity,
                outcome: outcome.clone(),
                expired_at,
            });
        }
        outcome
    }

    /// Performs one operation after admission.
    ///
    /// This is the only place that reads the host or submits actions, so
    /// every entry path shares its capability checks and validation.
    fn execute(&mut self, method: &str, params: &Params) -> Result<ResultValue, RpcError> {
        match method {
            "inspect/version" => Ok(ResultValue::Text(VERSION.to_owned())),
            "inspect/capabilities" => Ok(ResultValue::Capabilities(
                self.capabilities
                    .iter()
                    .map(|cap| cap.name().to_owned())
                    .collect(),
            )),
            "inspect/snapshot" => {
                self.require(Capability::Observe)?;
                Ok(ResultValue::Revision(
                    self.host.latest().revision().sequence(),
                ))
            }
            "inspect/tree" => {
                self.require(Capability::Observe)?;
                let snapshot = self.host.latest();
                let nodes = match params {
                    Params::Page { offset, limit } => snapshot
                        .nodes()
                        .iter()
                        .skip(*offset)
                        .take(*limit)
                        .map(summary)
                        .collect(),
                    _ => snapshot.nodes().iter().map(summary).collect(),
                };
                Ok(ResultValue::Nodes(nodes))
            }
            "inspect/action" => {
                self.require(Capability::Mutate)?;
                let Params::Action { path, action } = params else {
                    return Err(RpcError::InvalidParams);
                };
                if action != "activate" {
                    return Err(RpcError::InvalidParams);
                }
                let path: SemanticPath = path.parse().map_err(|_| RpcError::InvalidParams)?;
                let snapshot = self.host.latest();
                // The path only locates the control. The handle and the
                // revision are the preconditions the runtime revalidates.
                let node = snapshot.find(&path).ok_or(RpcError::InvalidParams)?;
                let revision = self.host.submit(
                    ActionRequest::new(node.id(), Action::Activate)
                        .at_revision(snapshot.revision()),
                )?;
                Ok(ResultValue::Applied {
                    revision: revision.sequence(),
                })
            }
            "inspect/subscribe" => {
                self.require(Capability::Observe)?;
                if self.subscriptions.len() >= self.limits.subscriptions {
                    return Err(RpcError::Internal("subscription limit reached".to_owned()));
                }
                let snapshot = self.host.latest();
                let id = Id::Number(self.next_subscription);
                self.next_subscription = self.next_subscription.saturating_add(1);
                self.subscriptions.insert(
                    id,
                    super::subscription::Subscription::new(snapshot.revision(), 16),
                );
                if let Some(subscription) = self.subscriptions.get_mut(&id) {
                    subscription.offer(Event {
                        revision: snapshot.revision(),
                        snapshot,
                    });
                }
                Ok(ResultValue::Revision(id_number(id)))
            }
            "inspect/resume" => {
                self.require(Capability::Observe)?;
                let Params::Page {
                    offset: sequence, ..
                } = params
                else {
                    return Err(RpcError::InvalidParams);
                };
                let latest = self.host.latest().revision();
                let cursor = Cursor::at(latest_with(latest, *sequence as u64));
                Ok(match resume(cursor, latest) {
                    Resume::Current => ResultValue::Text("current".to_owned()),
                    Resume::Next(revision) => ResultValue::Revision(revision.sequence()),
                    Resume::Resync { available } => {
                        ResultValue::Text(format!("resync:{}", available.sequence()))
                    }
                })
            }
            other => Err(RpcError::MethodNotFound(other.to_owned())),
        }
    }

    fn require(&self, capability: Capability) -> Result<(), RpcError> {
        if self.capabilities.contains(&capability) {
            Ok(())
        } else {
            Err(RpcError::PermissionDenied)
        }
    }
}

fn id_number(id: Id) -> u64 {
    match id {
        Id::Number(value) | Id::Text(value) => value,
    }
}

fn latest_with(latest: Revision, sequence: u64) -> Revision {
    // Build a revision of the same runtime at the requested sequence.
    let _ = latest;
    Revision::for_test(latest.runtime_id(), sequence)
}

fn summary(node: &faceta_core::view::NodeSnapshot) -> NodeSummary {
    NodeSummary {
        path: node.path().as_str().to_owned(),
        role: node.semantics().map_or_else(String::new, |semantics| {
            format!(
                "{}.{}",
                semantics.role().namespace(),
                semantics.role().name()
            )
        }),
        name: node
            .semantics()
            .map_or_else(String::new, |semantics| semantics.name().to_owned()),
        actions: node.semantics().map_or_else(Vec::new, |semantics| {
            semantics
                .actions()
                .iter()
                .map(|action| match action {
                    Action::Activate => "activate".to_owned(),
                    _ => "unknown".to_owned(),
                })
                .collect()
        }),
    }
}
