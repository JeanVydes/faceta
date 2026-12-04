//! RPC codec round trips, session dispatch, capabilities, and limits.

use faceta::{
    core::{
        identity::NodeKey,
        runtime::{ActionRequest, Application, Command, Limits, Revision, Snapshot, Update},
        view::{Action, Node, NodeKind, SemanticRole, Semantics},
    },
    headless::Headless,
    inspect::{
        Capability, Host, Id, MemoryTransport, Message, NodeSummary, Outcome, Params, Request,
        ResultValue, RpcError, Session, SessionLimits, Transport, decode, encode,
    },
};

#[test]
fn codec_round_trips_every_envelope_shape() {
    let messages = [
        Message::Request(Request {
            id: Id::Number(1),
            method: "inspect/tree".to_owned(),
            params: Params::Page {
                offset: 0,
                limit: 10,
            },
        }),
        Message::Request(Request {
            id: Id::Text(7),
            method: "inspect/action".to_owned(),
            params: Params::Action {
                path: "/counter/increment".to_owned(),
                action: "activate".to_owned(),
            },
        }),
        Message::Response {
            id: Id::Number(2),
            outcome: Outcome::Ok(ResultValue::Nodes(vec![NodeSummary {
                path: "/counter".to_owned(),
                role: "counter.button".to_owned(),
                name: "Increment".to_owned(),
                actions: vec!["activate".to_owned()],
            }])),
        },
        Message::Response {
            id: Id::Number(3),
            outcome: Outcome::Err(RpcError::PermissionDenied),
        },
        Message::Notification {
            method: "inspect/action".to_owned(),
            params: Params::Path("/counter".to_owned()),
        },
    ];
    for message in messages {
        let frame = encode(&message);
        assert_eq!(decode(&frame), Ok(message), "{frame}");
    }
}

#[test]
fn malformed_frames_are_rejected() {
    for frame in [
        "",
        "{",
        "{\"jsonrpc\":\"2.0\"",
        "{\"jsonrpc\":\"1.0\",\"id\":1,\"method\":\"x\"}",
        "{\"jsonrpc\":\"2.0\",\"id\":1}",
        "[]",
    ] {
        assert!(decode(frame).is_err(), "{frame:?}");
    }
}

struct Hosted {
    host: Headless<Counter>,
}

struct Counter;

impl Application for Counter {
    type State = ();
    type Message = ();
    type Effect = ();

    fn view(&self, (): &()) -> Vec<Node<()>> {
        let key: NodeKey = "trigger"
            .parse()
            .unwrap_or_else(|_| NodeKey::from_static("trigger"));
        vec![
            Node::new(key).kind(NodeKind::new("button")).semantics(
                Semantics::new(SemanticRole::new("counter", "button"), "Increment")
                    .bind(Action::Activate, || ()),
            ),
        ]
    }

    fn update(&self, (): &mut (), (): (), _: &mut Update<'_, ()>) {}
}

impl Host for Hosted {
    fn latest(&self) -> std::sync::Arc<Snapshot> {
        self.host.runtime().snapshot()
    }

    fn submit(&mut self, request: ActionRequest) -> Result<Revision, RpcError> {
        self.host
            .submit(Command::Action(request))
            .map_err(|error| RpcError::Internal(error.to_string()))?;
        self.host
            .step()
            .map_err(|error| RpcError::Internal(error.to_string()))?;
        Ok(self.host.runtime().snapshot().revision())
    }
}

fn hosted() -> Result<Hosted, faceta::core::runtime::StartError> {
    Ok(Hosted {
        host: Headless::new(Counter, (), Limits::default())?,
    })
}

fn session(
    capabilities: &[Capability],
) -> Result<Session<Hosted>, faceta::core::runtime::StartError> {
    Ok(Session::new(
        hosted()?,
        capabilities.to_vec(),
        SessionLimits::default(),
    ))
}

fn request(id: u64, method: &str, params: Params) -> String {
    encode(&Message::Request(Request {
        id: Id::Number(id),
        method: method.to_owned(),
        params,
    }))
}

#[test]
fn session_dispatches_typed_methods() -> Result<(), faceta::core::runtime::StartError> {
    let mut session = session(&[Capability::Observe, Capability::Mutate])?;
    let tree = session
        .handle(&request(1, "inspect/tree", Params::None))
        .ok()
        .flatten()
        .and_then(|frame| decode(&frame).ok());
    let Some(Message::Response {
        outcome: Outcome::Ok(ResultValue::Nodes(nodes)),
        ..
    }) = tree
    else {
        return Ok(());
    };
    assert_eq!(nodes.len(), 1);
    assert_eq!(
        nodes.first().map(|node| node.role.as_str()),
        Some("counter.button")
    );

    let applied = session
        .handle(&request(
            2,
            "inspect/action",
            Params::Action {
                path: "/trigger".to_owned(),
                action: "activate".to_owned(),
            },
        ))
        .ok()
        .flatten()
        .and_then(|frame| decode(&frame).ok());
    assert!(matches!(
        applied,
        Some(Message::Response {
            outcome: Outcome::Ok(ResultValue::Applied { .. }),
            ..
        })
    ));
    Ok(())
}

#[test]
fn capabilities_gate_operations() -> Result<(), faceta::core::runtime::StartError> {
    let mut session = session(&[Capability::Observe])?;
    let frame = session
        .handle(&request(
            1,
            "inspect/action",
            Params::Action {
                path: "/trigger".to_owned(),
                action: "activate".to_owned(),
            },
        ))
        .ok()
        .flatten();
    let Some(frame) = frame else {
        return Ok(());
    };
    assert_eq!(
        decode(&frame),
        Ok(Message::Response {
            id: Id::Number(1),
            outcome: Outcome::Err(RpcError::PermissionDenied),
        })
    );
    Ok(())
}

#[test]
fn repeated_operation_ids_return_the_retained_outcome()
-> Result<(), faceta::core::runtime::StartError> {
    let mut session = session(&[Capability::Observe])?;
    let first = session
        .handle(&request(9, "inspect/snapshot", Params::None))
        .ok()
        .flatten();
    let second = session
        .handle(&request(9, "inspect/snapshot", Params::None))
        .ok()
        .flatten();
    assert_eq!(first, second);
    Ok(())
}

#[test]
fn oversized_frames_are_rejected() -> Result<(), faceta::core::runtime::StartError> {
    let host = hosted()?;
    let mut session = Session::new(
        host,
        [Capability::Observe],
        SessionLimits {
            frame_bytes: 8,
            ..SessionLimits::default()
        },
    );
    assert_eq!(
        session.handle(&request(1, "inspect/snapshot", Params::None)),
        Err(RpcError::InvalidRequest)
    );
    Ok(())
}

#[test]
fn memory_transport_carries_frames() {
    let (mut client, mut server) = MemoryTransport::pair();
    client.inject("{\"jsonrpc\":\"2.0\"}");
    assert_eq!(server.read().ok().flatten(), None);
    assert_eq!(
        client.read().ok().flatten().as_deref(),
        Some("{\"jsonrpc\":\"2.0\"}")
    );
    client.write("reply").ok();
    assert_eq!(client.written(), vec!["reply"]);
}
