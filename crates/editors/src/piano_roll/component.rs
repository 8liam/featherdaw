//! Piano roll view.

use gpui::{
    AnyView, App, AppContext as _, Context, FocusHandle, Focusable, IntoElement, Render, Window,
};

use super::types::PianoRoll;
use crate::shared::{
    header::EditorHeader,
    types::{Editor, Kind},
};

impl PianoRoll {
    /// Creates the piano roll.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| Editor::new(Kind::PianoRoll, window, cx));
        let header = cx.new(|cx| EditorHeader::new(editor.clone(), cx));
        Self { editor, header }
    }

    /// The toolbar for `FloatingPanel::set_header_controls`: menu arrow, tools
    /// and title in FL order. Shown in the editor itself while
    /// `TOOLBAR_PLACEMENT` is `ToolbarPlacement::InEditor`.
    pub fn header_controls(&self) -> AnyView {
        self.header.clone().into()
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
