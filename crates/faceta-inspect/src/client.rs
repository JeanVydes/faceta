//! A small client that speaks the versioned RPC protocol over any transport.
//!
//! The client correlates responses by identifier and keeps a table of the
//! methods it sent, so a duplicate or unsolicited response is a typed error
//! rather than a silent mix-up.

use std::collections::BTreeMap;

use super::{
    codec,
    rpc::{Id, Message, Outcome, Params, Request, ResultValue, RpcError},
    transport::Transport,
};

/// A connected client with pending requests.
pub struct Client<T: Transport> {
    transport: T,
    next_id: u64,
    pending: BTreeMap<Id, String>,
}

impl<T: Transport> Client<T> {
    /// Wraps an established transport.
    pub fn new(transport: T) -> Self {
        Self {
            transport,
            next_id: 0,
            pending: BTreeMap::new(),
        }
    }

    /// Sends a request and returns the identifier used to await it.
    ///
    /// # Errors
    ///
    /// Returns a typed error when the transport cannot write.
    pub fn call(&mut self, method: &str, params: Params) -> Result<Id, RpcError> {
        let id = Id::Number(self.next_id);
        self.next_id = self.next_id.saturating_add(1);
        let frame = codec::encode(&Message::Request(Request {
            id,
            method: method.to_owned(),
            params,
        }));
        self.transport.write(&frame)?;
        self.pending.insert(id, method.to_owned());
        Ok(id)
    }

    /// Reads the next response and returns its identifier with the outcome.
    ///
    /// # Errors
    ///
    /// Rejects unsolicited responses and malformed frames.
    pub fn poll(&mut self) -> Result<Option<(Id, Outcome)>, RpcError> {
        let Some(frame) = self.transport.read()? else {
            return Ok(None);
        };
        let message = codec::decode(&frame)?;
        let Message::Response { id, outcome } = message else {
            return Err(RpcError::InvalidRequest);
        };
        if self.pending.remove(&id).is_none() {
            return Err(RpcError::InvalidRequest);
        }
        Ok(Some((id, outcome)))
    }

    /// Sends a request and reads its response.
    ///
    /// # Errors
    ///
    /// Returns a typed error when the request fails or the response is lost.
    pub fn request(&mut self, method: &str, params: Params) -> Result<ResultValue, RpcError> {
        let id = self.call(method, params)?;
        loop {
            match self.poll()? {
                Some((answered, Outcome::Ok(value))) if answered == id => return Ok(value),
                Some((answered, Outcome::Err(error))) if answered == id => return Err(error),
                Some(_) => continue,
                None => return Err(RpcError::Internal("connection closed".to_owned())),
            }
        }
    }

    /// Returns how many requests await a response.
    pub fn pending(&self) -> usize {
        self.pending.len()
    }

    /// Returns the underlying transport for test injection.
    pub fn transport_mut(&mut self) -> &mut T {
        &mut self.transport
    }
}
