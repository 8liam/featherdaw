//! Piano roll view.

use gpui::{App, AppContext as _, Context, FocusHandle, Focusable, IntoElement, Render, Window};

use super::types::PianoRoll;
use crate::shared::types::{Editor, Kind};

impl PianoRoll {
    /// Creates the piano roll.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            editor: cx.new(|cx| Editor::new(Kind::PianoRoll, window, cx)),
        }
    }
}

impl Focusable for PianoRoll {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.editor.read(cx).focus_handle()
    }
}

impl Render for PianoRoll {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.editor.clone()
    }
}
