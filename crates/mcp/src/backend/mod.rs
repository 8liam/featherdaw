//! Live and headless backends and the mode rule of docs/mcp.md section 2.

mod live;
mod probe;
mod studio;
mod types;

pub use live::LiveClient;
pub use probe::{SocketState, socket_state};
pub use studio::Studio;
pub use types::{ConnectionStatus, ModeName};
