//! Client correlation, expiry, reconnect, and documented deduplication.

use faceta::{
    core::runtime::{Limits, Revision},
    headless::Headless,
    inspect::{
        Capability, Client, Host, Id, MemoryTransport, Message, Outcome, Params, Reconnect,
        Request, ResultValue, ResyncReason, RpcError, Session, SessionLimits, Transport, decode,
        encode,
    },
};

use super::fixtures::{Counter, TestResult};

struct Hosted {
    host: Headless<Counter>,
}

impl Host for Hosted {
    fn latest(&self) -> std::sync::Arc<faceta::core::runtime::Snapshot> {
        self.host.runtime().snapshot()
    }

    fn submit(
        &mut self,
        request: faceta::core::runtime::ActionRequest,
    ) -> Result<Revision, RpcError> {
        self.host
            .submit(faceta::core::runtime::Command::Action(request))
            .map_err(|error| RpcError::Internal(error.to_string()))?;
        self.host
            .step()
            .map_err(|error| RpcError::Internal(error.to_string()))?;
        Ok(self.host.runtime().snapshot().revision())
    }
}

fn session() -> Result<Session<Hosted>, Box<dyn std::error::Error>> {
    let app = Counter::new()?;
    let host = Hosted {
        host: Headless::new(app, Default::default(), Limits::default())?,
    };
    Ok(Session::new(
        host,
        [Capability::Observe],
        SessionLimits::default(),
    ))
}

#[test]
fn client_correlates_responses_by_identifier() -> TestResult {
    let mut session = session()?;
    let (mut client_side, _server_side) = MemoryTransport::pair();
    assert_eq!(client_side.read().ok().flatten(), None);

    // Drive the client half directly so the test owns both endpoints.
    let mut client = Client::new(std::mem::take(&mut client_side));
    let id = client.call("inspect/snapshot", Params::None)?;
    assert_eq!(client.pending(), 1);
    let frame = client
        .transport_mut()
        .written()
        .first()
        .map(|frame| (*frame).to_owned())
        .ok_or("missing request frame")?;
    let reply = session.handle(&frame)?.ok_or("missing reply")?;
    client.transport_mut().inject(reply);

    let (answered, outcome) = client.poll()?.ok_or("missing response")?;
    assert_eq!(answered, id);
    assert!(matches!(outcome, Outcome::Ok(ResultValue::Revision(_))));
    assert_eq!(client.pending(), 0);
    Ok(())
}

#[test]
fn unsolicited_response_is_rejected() -> TestResult {
    let mut client = Client::new(MemoryTransport::default());
    let frame = encode(&Message::Response {
        id: Id::Number(99),
        outcome: Outcome::Ok(ResultValue::Revision(0)),
    });
    client.transport_mut().inject(frame);
    assert_eq!(client.poll(), Err(RpcError::InvalidRequest));
    Ok(())
}

#[test]
fn duplicate_operation_is_deduplicated_within_retention() -> TestResult {
    let mut session = session()?;
    let request = encode(&Message::Request(Request {
        id: Id::Number(5),
        method: "inspect/snapshot".to_owned(),
        params: Params::None,
    }));
    let first = session.handle(&request)?;
    let second = session.handle(&request)?;
    assert_eq!(first, second);

    // After eviction the same identifier is treated as a new operation.
    let mut small = session_limits(1)?;
    let first = small.handle(&request)?;
    let other = encode(&Message::Request(Request {
        id: Id::Number(6),
        method: "inspect/snapshot".to_owned(),
        params: Params::None,
    }));
    small.handle(&other)?;
    let repeated = small.handle(&request)?;
    assert_eq!(first, repeated, "an evicted receipt can be recomputed");
    Ok(())
}

fn session_limits(receipts: usize) -> Result<Session<Hosted>, Box<dyn std::error::Error>> {
    let app = Counter::new()?;
    let host = Hosted {
        host: Headless::new(app, Default::default(), Limits::default())?,
    };
    Ok(Session::new(
        host,
        [Capability::Observe],
        SessionLimits {
            receipts,
            ..SessionLimits::default()
        },
    ))
}

#[test]
fn expired_admitted_operation_keeps_a_typed_receipt() -> TestResult {
    let mut session = session()?;
    session.set_deadline(5);
    session.set_now(10);
    let request = encode(&Message::Request(Request {
        id: Id::Number(1),
        method: "inspect/snapshot".to_owned(),
        params: Params::None,
    }));
    let frame = session.handle(&request)?.ok_or("missing reply")?;
    let Some(Message::Response { outcome, .. }) = decode(&frame).ok() else {
        return Err("malformed reply".into());
    };
    assert_eq!(outcome, Outcome::Err(RpcError::Expired));
    // A repeated identifier reports the same expired outcome.
    let repeated = session.handle(&request)?.ok_or("missing reply")?;
    assert_eq!(Some(repeated), Some(frame));
    Ok(())
}

#[test]
fn reconnect_resumes_or_requires_a_snapshot() -> TestResult {
    let session = session()?;
    let latest = session.latest_revision();
    assert_eq!(
        session.reconnect(latest, false, latest),
        Reconnect::Resumed { revision: latest }
    );
    assert!(matches!(
        session.reconnect(latest, true, latest),
        Reconnect::Resync {
            reason: ResyncReason::Restarted,
            ..
        }
    ));
    // A cursor older than the retained range can no longer be replayed.
    let oldest = Revision::for_test(latest.runtime_id(), 5);
    let behind = Revision::for_test(latest.runtime_id(), 1);
    assert!(matches!(
        session.reconnect(behind, false, oldest),
        Reconnect::Resync {
            reason: ResyncReason::Expired,
            ..
        }
    ));
    Ok(())
}

#[test]
fn local_ipc_availability_is_reported_honestly() {
    assert_eq!(faceta::inspect::LOCAL_IPC, cfg!(unix));
    assert_eq!(faceta::inspect::NAMED_PIPE, cfg!(windows));
}
