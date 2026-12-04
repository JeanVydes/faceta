//! Newline-framed local IPC.
//!
//! The in-memory transport is the conformance reference. On Unix the local
//! transport is a Unix-domain socket. Windows named pipes are the remaining
//! platform adapter: this build reports them as unavailable instead of
//! silently substituting another mechanism.

use std::io::{BufRead, BufReader, Write};

use super::rpc::RpcError;

/// A bidirectional frame transport.
pub trait Transport {
    /// Reads the next frame, or `None` at end of stream.
    ///
    /// # Errors
    ///
    /// Returns a typed error for malformed or oversized frames.
    fn read(&mut self) -> Result<Option<String>, RpcError>;

    /// Writes one frame.
    ///
    /// # Errors
    ///
    /// Returns a typed error when the peer is gone.
    fn write(&mut self, frame: &str) -> Result<(), RpcError>;
}

/// Two connected in-memory endpoints.
#[derive(Debug, Default)]
pub struct MemoryTransport {
    incoming: std::collections::VecDeque<String>,
    outgoing: std::collections::VecDeque<String>,
}

impl MemoryTransport {
    /// Creates a connected pair of endpoints.
    pub fn pair() -> (Self, Self) {
        (Self::default(), Self::default())
    }

    /// Queues a frame as if the peer had written it.
    pub fn inject(&mut self, frame: impl Into<String>) {
        self.incoming.push_back(frame.into());
    }

    /// Returns everything written by this endpoint.
    pub fn written(&self) -> Vec<&str> {
        self.outgoing.iter().map(String::as_str).collect()
    }
}

impl Transport for MemoryTransport {
    fn read(&mut self) -> Result<Option<String>, RpcError> {
        Ok(self.incoming.pop_front())
    }

    fn write(&mut self, frame: &str) -> Result<(), RpcError> {
        self.outgoing.push_back(frame.to_owned());
        Ok(())
    }
}

/// Whether this build has a local IPC transport for the current target.
pub const LOCAL_IPC: bool = cfg!(unix);

/// Whether this build can open a Windows named pipe.
///
/// The adapter is not implemented yet, so this is `false` on every target.
/// It stays a constant instead of a `cfg` so callers can branch on it and
/// report the limitation instead of failing to compile.
pub const NAMED_PIPE: bool = false;

/// A local IPC connection over a Unix-domain socket.
#[cfg(unix)]
#[derive(Debug)]
pub struct LocalIpc {
    reader: BufReader<std::os::unix::net::UnixStream>,
    writer: std::os::unix::net::UnixStream,
}

#[cfg(unix)]
impl LocalIpc {
    /// Connects to a server socket path.
    ///
    /// # Errors
    ///
    /// Returns a typed error when the socket cannot be reached.
    pub fn connect(path: &std::path::Path) -> Result<Self, RpcError> {
        let stream = std::os::unix::net::UnixStream::connect(path)
            .map_err(|error| RpcError::Internal(error.to_string()))?;
        let writer = stream
            .try_clone()
            .map_err(|error| RpcError::Internal(error.to_string()))?;
        Ok(Self {
            reader: BufReader::new(stream),
            writer,
        })
    }
}

#[cfg(unix)]
impl Transport for LocalIpc {
    fn read(&mut self) -> Result<Option<String>, RpcError> {
        let mut line = String::new();
        let read = self
            .reader
            .read_line(&mut line)
            .map_err(|error| RpcError::Internal(error.to_string()))?;
        if read == 0 {
            return Ok(None);
        }
        Ok(Some(line.trim_end_matches('\n').to_owned()))
    }

    fn write(&mut self, frame: &str) -> Result<(), RpcError> {
        self.writer
            .write_all(frame.as_bytes())
            .and_then(|()| self.writer.write_all(b"\n"))
            .and_then(|()| self.writer.flush())
            .map_err(|error| RpcError::Internal(error.to_string()))
    }
}
