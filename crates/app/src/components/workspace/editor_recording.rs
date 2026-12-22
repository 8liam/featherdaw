//! Records the audio input for the audio editor, which has no access to the
//! audio devices.

use std::time::Instant;

use gpui::Context;
use studio_editors::audio_editor::AudioEditorEvent;
use studio_state::AppState;

use super::config::SONG_TAKE_RUNNING;
use super::types::Workspace;
use crate::audio::{self, input::InputCapture};

impl Workspace {
    pub(super) fn audio_editor_event(&mut self, event: AudioEditorEvent, cx: &mut Context<Self>) {
        match event {
            AudioEditorEvent::ToggleRecording => match self.editor_input.take() {
                Some(input) => self.finish_editor_recording(input, cx),
                None => self.start_editor_recording(cx),
            },
        }
    }

    /// Opens the first input pair and writes it to a take file from now on.
    fn start_editor_recording(&mut self, cx: &mut Context<Self>) {
        let started = if self.take.is_some() {
            Err(SONG_TAKE_RUNNING.to_owned())
        } else {
            let store = AppState::global(cx).project.read(cx);
            InputCapture::start(&audio::settings(cx), store.path(), 0)
                .map_err(|error| error.to_string())
        };
        let started = started.map(|input| {
            input.mark_start(Instant::now());
            self.editor_input = Some(input);
        });
        self.audio_editor
            .update(cx, |editor, cx| editor.recording_started(started, cx));
    }

    /// Hands over what was recorded when the input device goes away.
    pub(super) fn poll_editor_recording(&mut self, cx: &mut Context<Self>) {
        if let Some(input) = self.editor_input.take_if(|input| input.lost()) {
            self.finish_editor_recording(input, cx);
        }
    }

    fn finish_editor_recording(&mut self, input: InputCapture, cx: &mut Context<Self>) {
        let take = input
            .finish()
            .map(|take| take.map(|take| take.path))
            .map_err(|error| error.to_string());
        self.audio_editor
            .update(cx, |editor, cx| editor.recording_finished(take, cx));
    }
}
