//! One bidirectional frame link, over a Unix socket or stdio.
//!
//! The socket is a deliberate local endpoint: the CLI never opens a network
//! connection, and an unavailable platform fails explicitly instead of
//! pretending to have a transport.

use std::io::{BufRead, Write};

/// The peer closed the connection before answering.
#[derive(Debug, thiserror::Error)]
#[error("inspection endpoint closed the connection")]
pub struct Closed;

/// A connected endpoint.
pub struct Link {
    reader: Box<dyn BufRead>,
    writer: Box<dyn Write>,
}

impl Link {
    /// Opens a Unix-domain socket, or stdin/stdout when `endpoint` is empty.
    ///
    /// # Errors
    ///
    /// Returns a typed error when the socket cannot be reached or the platform
    /// has no local socket transport.
    pub fn open(endpoint: &str) -> Result<Self, Box<dyn std::error::Error>> {
        if endpoint.is_empty() {
            return Ok(Self {
                reader: Box::new(std::io::BufReader::new(std::io::stdin())),
                writer: Box::new(std::io::stdout()),
            });
        }
        #[cfg(unix)]
        {
            let stream = std::os::unix::net::UnixStream::connect(endpoint)?;
            let reader = std::io::BufReader::new(stream.try_clone()?);
            Ok(Self {
                reader: Box::new(reader),
                writer: Box::new(stream),
            })
        }
        #[cfg(not(unix))]
        {
            let _ = endpoint;
            Err(Box::new(Unavailable))
        }
    }

    /// Writes one frame followed by a newline.
    ///
    /// # Errors
    ///
    /// Returns the io error when the peer is gone.
    pub fn send(&mut self, frame: &str) -> std::io::Result<()> {
        self.writer.write_all(frame.as_bytes())?;
        self.writer.write_all(b"\n")?;
        self.writer.flush()
    }

    /// Reads one frame, or `None` at end of stream.
    ///
    /// # Errors
    ///
    /// Returns the io error when the stream cannot be read or the frame is not
    /// valid UTF-8.
    pub fn receive(&mut self) -> std::io::Result<Option<String>> {
        let mut line = String::new();
        let read = self.reader.read_line(&mut line)?;
        if read == 0 {
            return Ok(None);
        }
        Ok(Some(line.trim_end_matches('\n').to_owned()))
    }
}

/// The platform has no local inspection transport.
#[cfg(not(unix))]
#[derive(Debug, thiserror::Error)]
#[error("no local inspection transport is available on this platform")]
pub struct Unavailable;

/// Opens the endpoint named on the command line.
///
/// # Errors
///
/// Propagates a connection or platform failure.
pub fn open(endpoint: &str) -> Result<Link, Box<dyn std::error::Error>> {
    Link::open(endpoint)
}
