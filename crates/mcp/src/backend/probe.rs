//! Checking whether the app's control socket answers.

use std::io::ErrorKind;
use std::os::unix::net::UnixStream;
use std::path::Path;

/// State of the socket file.
pub enum SocketState {
    /// No socket file: the app is not running.
    Absent,
    /// A socket file nobody accepts on, left by a crashed app.
    Stale,
    /// The app accepted a connection.
    Accepting(UnixStream),
}

/// Connects to `path` once.
pub fn socket_state(path: &Path) -> SocketState {
    if !path.exists() {
        return SocketState::Absent;
    }
    match UnixStream::connect(path) {
        Ok(stream) => SocketState::Accepting(stream),
        Err(error) => {
            if !matches!(
                error.kind(),
                ErrorKind::ConnectionRefused | ErrorKind::NotFound
            ) {
                tracing::warn!(%error, path = %path.display(), "control socket did not accept");
            }
            SocketState::Stale
        }
    }
}
