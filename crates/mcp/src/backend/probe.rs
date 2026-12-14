//! Checking whether the app's control socket answers.

use std::path::Path;

/// The stream to the app's control socket.
#[cfg(unix)]
pub type ControlStream = std::os::unix::net::UnixStream;
/// The app serves no control socket off Unix, so this is never constructed there.
#[cfg(not(unix))]
pub type ControlStream = std::net::TcpStream;

/// State of the socket file.
#[cfg_attr(
    not(unix),
    allow(
        dead_code,
        reason = "only Unix builds of the app serve a control socket"
    )
)]
pub enum SocketState {
    /// No socket file: the app is not running.
    Absent,
    /// A socket file nobody accepts on, left by a crashed app.
    Stale,
    /// The app accepted a connection.
    Accepting(ControlStream),
}

/// Connects to `path` once.
#[cfg(unix)]
pub fn socket_state(path: &Path) -> SocketState {
    use std::io::ErrorKind;

    if !path.exists() {
        return SocketState::Absent;
    }
    match ControlStream::connect(path) {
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

/// The app serves no control socket off Unix, so the server always runs headless.
#[cfg(not(unix))]
pub fn socket_state(_path: &Path) -> SocketState {
    SocketState::Absent
}
