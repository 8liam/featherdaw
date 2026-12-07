//! Piano roll view types.

use crate::shared::types::Editor;
use gpui::Entity;

/// The note editor.
pub struct PianoRoll {
    pub(super) editor: Entity<Editor>,
}

pub(crate) fn editor_context(typing_piano: bool) -> &'static str {
    if typing_piano {
        super::config::TYPING_CONTEXT
    } else {
        super::config::KEY_CONTEXT
    }
}
