//! File > Export > MIDI file, File > Import > MIDI file and Tools > Dump
//! score log to selected pattern.

use std::path::{Path, PathBuf};
use std::time::Instant;

use gpui::component::WindowExt as _;
use gpui::component::notification::Notification;
use gpui::{App, Context, PathPromptOptions, Window};
use studio_control::{Applied, Command, ControlError, Response, apply, export_midi};
use studio_core::PlayMode;
use studio_state::AppState;

use super::config::*;
use super::types::Workspace;
use crate::utils::with_extension;

fn notify(notification: Notification, window: &mut Window, cx: &mut App) {
    window.push_notification(notification, cx);
}

fn hint(text: String, cx: &mut App) {
    let workspace = AppState::global(cx).workspace.clone();
    workspace.update(cx, |state, cx| state.set_hint(text, cx));
}

/// Applies a command through the project store as one undo step.
fn apply_command(command: Command, cx: &mut App) -> Result<Response, ControlError> {
    let store = AppState::global(cx).project.clone();
    store.update(cx, |store, cx| {
        store.apply_with(
            |project| {
                let Applied { response, undo } = apply(project, command)?;
                Ok::<_, ControlError>((response, undo.map(|undo| (undo.label, undo.inverse))))
            },
            cx,
        )
    })
}

impl Workspace {
    /// Asks for a file and writes the current pattern (pattern mode) or the
    /// arrangement (song mode) to it, as FL's File > Export > MIDI file.
    pub(super) fn export_midi(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let app = AppState::global(cx);
        let state = app.workspace.read(cx);
        let pattern = (state.play_mode == PlayMode::Pattern).then_some(state.current_pattern);
        let store = app.project.read(cx);
        let current = store.path().map(Path::to_path_buf);
        let stem = current.as_deref().and_then(Path::file_stem).map_or_else(
            || store.project().meta.name.clone(),
            |stem| stem.to_string_lossy().into_owned(),
        );
        let folder = current
            .as_deref()
            .and_then(Path::parent)
            .map(Path::to_path_buf)
            .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from("/"));
        let name = format!("{stem}.{MIDI_EXTENSION}");
        let picked = cx.prompt_for_new_path(&folder, Some(&name));
        cx.spawn_in(window, async move |this, cx| {
            let result = picked.await;
            let _ = this.update_in(cx, |_, window, cx| match result {
                Ok(Ok(Some(path))) => {
                    let path = with_extension(path, MIDI_EXTENSION);
                    let project = AppState::global(cx).project.read(cx).project().clone();
                    match export_midi(&project, path, pattern) {
                        Ok(Response::MidiExported { path, notes, .. }) => notify(
                            Notification::success(format!(
                                "{MIDI_EXPORTED} {notes} {MIDI_NOTES_SUFFIX}: {}",
                                path.display()
                            )),
                            window,
                            cx,
                        ),
                        Ok(_) => {}
                        Err(error) => notify(
                            Notification::error(format!("{MIDI_EXPORT_FAILED}: {error}")),
                            window,
                            cx,
                        ),
                    }
                }
                Ok(Err(error)) => notify(
                    Notification::error(format!("{DIALOG_FAILED}: {error}")),
                    window,
                    cx,
                ),
                _ => {}
            });
        })
        .detach();
    }

    /// Asks for a .mid file and imports it: into new channels and a new
    /// pattern, or with `piano_roll` into the selected channel's notes in the
    /// current pattern.
    pub(super) fn import_midi(
        &mut self,
        piano_roll: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(MIDI_IMPORT_PROMPT.into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = picked.await;
            let _ = this.update_in(cx, |this, window, cx| match result {
                Ok(Ok(Some(paths))) => {
                    if let Some(path) = paths.into_iter().next() {
                        this.import_midi_file(path, piano_roll, window, cx);
                    }
                }
                Ok(Err(error)) => notify(
                    Notification::error(format!("{DIALOG_FAILED}: {error}")),
                    window,
                    cx,
                ),
                _ => {}
            });
        })
        .detach();
    }

    /// Imports `path` as `import_midi` describes.
    pub(super) fn import_midi_file(
        &mut self,
        path: PathBuf,
        piano_roll: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let state = AppState::global(cx).workspace.read(cx);
        let (channel, pattern) = if piano_roll {
            (
                state.selected_channels.first().copied(),
                Some(state.current_pattern),
            )
        } else {
            (None, None)
        };
        if piano_roll && channel.is_none() {
            notify(Notification::warning(MIDI_NO_CHANNEL), window, cx);
            return;
        }
        let command = Command::ImportMidi {
            path,
            channel,
            pattern,
            processor: None,
            replace: false,
            set_tempo: None,
        };
        match apply_command(command, cx) {
            Ok(Response::MidiImported { pattern, notes, .. }) => {
                let workspace = AppState::global(cx).workspace.clone();
                workspace.update(cx, |state, cx| state.set_current_pattern(pattern, cx));
                hint(format!("{MIDI_IMPORTED} {notes} {MIDI_NOTES_SUFFIX}"), cx);
            }
            Ok(_) => {}
            Err(error) => notify(
                Notification::error(format!("{MIDI_IMPORT_FAILED}: {error}")),
                window,
                cx,
            ),
        }
    }

    /// Writes the played notes of the score log into the current pattern,
    /// as FL's Tools > Dump score log to selected pattern.
    pub(super) fn dump_score_log(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match studio_state::dump_score_log(None, Instant::now(), cx) {
            Ok((_, _, 0)) => hint(SCORE_LOG_EMPTY.to_owned(), cx),
            Ok((_, _, notes)) => hint(
                format!("{SCORE_LOG_DUMPED} {notes} {MIDI_NOTES_SUFFIX}"),
                cx,
            ),
            Err(error) => notify(Notification::warning(error.to_string()), window, cx),
        }
    }
}
