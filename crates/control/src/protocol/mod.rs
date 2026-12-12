//! Wire protocol for live mode: newline-delimited JSON over a Unix socket.

mod codec;
pub mod config;
mod errors;
mod socket;
mod types;

pub use codec::{decode_request, decode_response, encode_line};
pub use socket::socket_path;
pub use types::*;

#[cfg(test)]
mod tests;
