//! `library.json` in the config directory.

use crate::error::LibraryError;
use crate::types::LibraryConfig;

/// Reads the folder list. A missing file means an empty list.
pub fn load_config() -> Result<LibraryConfig, LibraryError> {
    // STUB(C): read <config_dir>/library.json.
    Ok(LibraryConfig::default())
}

/// Writes the folder list.
pub fn save_config(_config: &LibraryConfig) -> Result<(), LibraryError> {
    // STUB(C): atomic write through a temp file.
    Err(LibraryError::NotImplemented)
}
