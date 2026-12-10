//! Wire compatibility fixtures for the RPC schema.
//!
//! These strings are the first stable schema. A change that breaks them is a
//! deliberate compatibility decision and must update the fixture and the
//! changelog together.

use faceta_inspect::{
    Id, Message, NodeSummary, Outcome, Params, Request, ResultValue, RpcError, decode, encode,
};

const REQUEST: &str =
    r#"{"jsonrpc":"2.0","id":1,"method":"inspect/tree","params":{"offset":0,"limit":10}}"#;
const ACTION: &str = r#"{"jsonrpc":"2.0","id":"7","method":"inspect/action","params":{"path":"/a/b","action":"activate"}}"#;
const TREE: &str = r#"{"jsonrpc":"2.0","id":2,"result":{"nodes":[{"path":"/a","role":"x.y","name":"n","actions":["activate"]}]}}"#;
const ERROR: &str =
    r#"{"jsonrpc":"2.0","id":3,"error":{"code":-32003,"message":"permission denied"}}"#;

#[test]
fn decodes_the_stable_request_shape() {
    assert_eq!(
        decode(REQUEST),
        Ok(Message::Request(Request {
            id: Id::Number(1),
            method: "inspect/tree".to_owned(),
            params: Params::Page {
                offset: 0,
                limit: 10
            },
        }))
    );
}

#[test]
fn decodes_a_text_identifier() {
    assert_eq!(
        decode(ACTION),
        Ok(Message::Request(Request {
            id: Id::Text(7),
            method: "inspect/action".to_owned(),
            params: Params::Action {
                path: "/a/b".to_owned(),
                action: "activate".to_owned(),
            },
        }))
    );
}

#[test]
fn decodes_the_stable_result_shape() {
    assert_eq!(
        decode(TREE),
        Ok(Message::Response {
            id: Id::Number(2),
            outcome: Outcome::Ok(ResultValue::Nodes(vec![NodeSummary {
                path: "/a".to_owned(),
                role: "x.y".to_owned(),
                name: "n".to_owned(),
                actions: vec!["activate".to_owned()],
            }])),
        })
    );
}

#[test]
fn decodes_the_stable_error_shape() {
    assert_eq!(
        decode(ERROR),
        Ok(Message::Response {
            id: Id::Number(3),
            outcome: Outcome::Err(RpcError::PermissionDenied),
        })
    );
}

#[test]
fn encodes_a_request_that_decodes_back_to_the_same_value() {
    let message = Message::Request(Request {
        id: Id::Number(4),
        method: "inspect/snapshot".to_owned(),
        params: Params::None,
    });
    let frame = encode(&message);
    assert_eq!(
        frame,
        r#"{"jsonrpc":"2.0","id":4,"method":"inspect/snapshot","params":{}}"#
    );
    assert_eq!(decode(&frame), Ok(message));
}

#[test]
fn rejects_pathologically_nested_frames_without_overflowing_the_stack() {
    let deep = format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"x\",\"params\":{}{}}}",
        "[".repeat(100_000),
        "]".repeat(100_000)
    );
    assert_eq!(decode(&deep), Err(RpcError::InvalidRequest));
}

#[test]
fn accepts_reasonable_nesting() {
    let nested = format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"x\",\"params\":{}{}}}",
        "[".repeat(8),
        "]".repeat(8)
    );
    assert!(decode(&nested).is_ok());
}

#[test]
fn decodes_the_operation_conflict_error() {
    let frame = r#"{"jsonrpc":"2.0","id":5,"error":{"code":-32006,"message":"conflict"}}"#;
    assert_eq!(
        decode(frame),
        Ok(Message::Response {
            id: Id::Number(5),
            outcome: Outcome::Err(RpcError::OperationConflict),
        })
    );
}
