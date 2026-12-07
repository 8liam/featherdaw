//! Playlist view.

use gpui::{App, AppContext as _, Context, FocusHandle, Focusable, IntoElement, Render, Window};

use super::types::Playlist;
use crate::shared::types::{Editor, Kind};

impl Playlist {
    /// Creates the playlist.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            editor: cx.new(|cx| Editor::new(Kind::Playlist, window, cx)),
        }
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
