//! Location of the app's control socket.

use std::path::PathBuf;

use super::config::{SOCKET_FILE_NAME, SOCKET_PATH_MAX_BYTES};
use crate::error::ControlError;

/// `<config dir>/control.sock`, where the config dir honors
/// `FEATHERDAW_CONFIG_DIR`. Creates the config dir if missing. Fails when the
/// path does not fit in a Unix socket address.
pub fn socket_path() -> Result<PathBuf, ControlError> {
    let path = studio_utils::paths::config_dir()?.join(SOCKET_FILE_NAME);
    // The address also stores a terminating zero byte.
    if path.as_os_str().len() >= SOCKET_PATH_MAX_BYTES {
        return Err(ControlError::SocketPathTooLong(path));
    }
    Ok(path)
}
