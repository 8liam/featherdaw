//! Protocol constants.

/// Version of the request and response format. Bump on breaking changes.
pub const PROTOCOL_VERSION: u32 = 26;
/// File name of the app's control socket inside the config directory.
pub const SOCKET_FILE_NAME: &str = "control.sock";
/// Permission bits of the socket file: read and write for the user only.
pub const SOCKET_MODE: u32 = 0o600;
/// Longest socket path a Unix socket address holds on macOS, including the
/// terminating zero byte. Linux allows 108.
pub const SOCKET_PATH_MAX_BYTES: usize = 104;
/// Longest request or response line, in bytes, without the newline.
pub const MAX_LINE_BYTES: usize = 16 * 1024 * 1024;
/// Ends every request and response line.
pub const LINE_TERMINATOR: char = '\n';
