//! Client for the app's control socket: newline-delimited JSON, one request at a time.

use std::io::{BufRead, BufReader, Read, Write};

use studio_control::protocol_config::{MAX_LINE_BYTES, PROTOCOL_VERSION};
use studio_control::{
    ErrorCode, Outcome, Request, RequestId, RequestPayload, Response, WireError, decode_response,
    encode_line,
};

use super::probe::ControlStream;
use crate::config::{LIVE_READ_TIMEOUT, LIVE_WRITE_TIMEOUT};
use crate::error::ToolError;

/// A connection to the running app after a successful `hello`.
pub struct LiveClient {
    reader: BufReader<ControlStream>,
    writer: ControlStream,
    next_id: u64,
}

impl LiveClient {
    /// Sends `hello` on `stream`. A version mismatch is an error, never a fallback.
    pub fn handshake(stream: ControlStream) -> Result<Self, ToolError> {
        stream.set_read_timeout(Some(LIVE_READ_TIMEOUT))?;
        stream.set_write_timeout(Some(LIVE_WRITE_TIMEOUT))?;
        let writer = stream.try_clone()?;
        let mut client = Self {
            reader: BufReader::new(stream),
            writer,
            next_id: 0,
        };
        let hello = RequestPayload::Hello {
            protocol_version: PROTOCOL_VERSION,
        };
        match client.send(hello)? {
            Ok(Response::Hello {
                protocol_version, ..
            }) if protocol_version == PROTOCOL_VERSION => Ok(client),
            Ok(Response::Hello {
                protocol_version, ..
            }) => Err(ToolError::VersionMismatch(format!(
                "the app speaks protocol {protocol_version}, this server speaks {PROTOCOL_VERSION}"
            ))),
            Ok(other) => Err(ToolError::Unexpected(format!("{other:?}"))),
            Err(WireError {
                code: ErrorCode::Protocol,
                message,
            }) => Err(ToolError::VersionMismatch(message)),
            Err(error) => Err(error.into()),
        }
    }

    /// Sends one request and waits for its response. The outer error is a
    /// broken connection: `ToolError::Io` when the request was not written,
    /// `ToolError::Unanswered` when it was written but no reply came. The
    /// inner error is the app refusing the request.
    pub fn send(
        &mut self,
        payload: RequestPayload,
    ) -> Result<Result<Response, WireError>, ToolError> {
        self.next_id += 1;
        let id = RequestId(self.next_id);
        let line = encode_line(&Request { id, payload })?;
        self.writer.write_all(line.as_bytes())?;
        self.writer.flush()?;
        loop {
            let mut line = String::new();
            let limit = u64::try_from(MAX_LINE_BYTES).unwrap_or(u64::MAX) + 1;
            // Past this point the app may have applied the request, so a
            // failure must not lead to a resend.
            let read = (&mut self.reader)
                .take(limit)
                .read_line(&mut line)
                .map_err(ToolError::Unanswered)?;
            if read == 0 {
                return Err(ToolError::Unanswered(std::io::Error::from(
                    std::io::ErrorKind::UnexpectedEof,
                )));
            }
            let envelope = decode_response(&line)?;
            if envelope.id != id {
                tracing::warn!(?envelope.id, ?id, "skipping a reply to another request");
                continue;
            }
            return Ok(match envelope.result {
                Outcome::Ok(response) => Ok(*response),
                Outcome::Error(error) => Err(error),
            });
        }
    }
}
