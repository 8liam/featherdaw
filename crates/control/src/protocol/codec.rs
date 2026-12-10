//! Encoding and decoding protocol lines.

use serde::Serialize;

use super::config::{LINE_TERMINATOR, MAX_LINE_BYTES};
use super::types::{Request, ResponseEnvelope};
use crate::error::ControlError;

fn check_length(line: &str) -> Result<&str, ControlError> {
    let line = line.trim_end_matches(LINE_TERMINATOR);
    if line.len() > MAX_LINE_BYTES {
        return Err(ControlError::LineTooLong(line.len()));
    }
    Ok(line)
}

/// One JSON object followed by a newline. serde_json escapes newlines inside
/// strings, so the output is always a single line.
pub fn encode_line<T: Serialize>(message: &T) -> Result<String, ControlError> {
    let mut line = serde_json::to_string(message)?;
    if line.len() > MAX_LINE_BYTES {
        return Err(ControlError::LineTooLong(line.len()));
    }
    line.push(LINE_TERMINATOR);
    Ok(line)
}

/// Parses one request line, with or without its newline.
pub fn decode_request(line: &str) -> Result<Request, ControlError> {
    Ok(serde_json::from_str(check_length(line)?)?)
}

/// Parses one response line, with or without its newline.
pub fn decode_response(line: &str) -> Result<ResponseEnvelope, ControlError> {
    Ok(serde_json::from_str(check_length(line)?)?)
}
