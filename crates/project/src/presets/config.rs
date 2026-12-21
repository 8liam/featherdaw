//! User preset constants.

/// Most characters of a preset name.
pub(super) const PRESET_NAME_MAX: usize = 64;
pub(super) const EMPTY_NAME: &str = "the name is empty";
pub(super) const LONG_NAME: &str = "the name is longer than 64 characters";
/// Favourites file inside the user preset folder.
pub(super) const FAVOURITES_FILE: &str = "favourites.json";
pub(super) const FAVOURITES_VERSION: u32 = 1;
/// Prefixes of favourite keys.
pub(super) const FACTORY_KEY_PREFIX: &str = "factory:";
pub(super) const USER_KEY_PREFIX: &str = "user:";
