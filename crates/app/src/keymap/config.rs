//! Keystrokes and context predicates.

/// Starts or stops playback.
pub(crate) const TOGGLE_PLAY: &str = "space";
/// Quits the app.
pub(crate) const QUIT: &str = "cmd-q";
/// Workspace bindings without Cmd must not fire while typing in an input.
pub(crate) const WORKSPACE_NOT_INPUT: &str = "Workspace && !Input";
