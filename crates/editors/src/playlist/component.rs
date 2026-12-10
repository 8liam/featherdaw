//! Playlist view.

use gpui::{
    AnyView, App, AppContext as _, Context, FocusHandle, Focusable, IntoElement, Render, Window,
};

use super::types::Playlist;
use crate::shared::{
    header::EditorHeader,
    types::{Editor, Kind},
};

impl Playlist {
    /// Creates the playlist.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| Editor::new(Kind::Playlist, window, cx));
        let header = cx.new(|cx| EditorHeader::new(editor.clone(), cx));
        Self { editor, header }
    }

    /// The toolbar for `FloatingPanel::set_header_controls`: menu arrow, tools
    /// and title in FL order. Shown in the editor itself while
    /// `TOOLBAR_PLACEMENT` is `ToolbarPlacement::InEditor`.
    pub fn header_controls(&self) -> AnyView {
        self.header.clone().into()
    }

    /// Supplies peaks to show before the sample store has them.
    pub fn set_waveform_peaks(
        &mut self,
        id: studio_core::SampleId,
        peaks: std::sync::Arc<studio_core::WaveformPeaks>,
        cx: &mut Context<Self>,
    ) {
        self.editor
            .update(cx, |editor, cx| editor.set_waveform_peaks(id, peaks, cx));
    }
}

impl Focusable for Playlist {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.editor.read(cx).focus_handle()
    }
}

impl Render for Playlist {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.editor.clone()
    }
}
