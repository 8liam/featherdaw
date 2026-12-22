//! Writes the settings window's values.

use gpui::component::{WindowExt as _, notification::Notification};
use gpui::{App, Entity, WeakEntity, Window};
use studio_core::{
    Bpm, Edit, MpeMode, MpeSettings, ProjectInfo, TEMPO_MAX, TEMPO_MIN, TimeSignature,
};
use studio_state::AppState;

use super::config::*;
use super::devices::{persist, read_devices, selected_number};
use super::types::{Draft, Fields};
use crate::audio;
use crate::components::workspace::types::Workspace;

fn error(window: &mut Window, message: impl Into<gpui::SharedString>, cx: &mut App) {
    window.push_notification(Notification::error(message.into()), cx);
}

fn parse_tempo(fields: &Fields, cx: &App) -> Option<Bpm> {
    let tempo: f64 = fields.project.tempo.read(cx).value().trim().parse().ok()?;
    (TEMPO_MIN..=TEMPO_MAX)
        .contains(&tempo)
        .then_some(Bpm(tempo))
}

/// The recording offset field in microseconds, when it holds a number of
/// milliseconds in range.
fn parse_offset(fields: &Fields, cx: &App) -> Option<i32> {
    let ms: f64 = fields
        .devices
        .latency
        .read(cx)
        .value()
        .trim()
        .parse()
        .ok()?;
    let us = (ms * MICROS_PER_MS).round();
    let range = studio_project::config::RECORD_OFFSET_US_RANGE;
    (us.is_finite() && us >= f64::from(*range.start()) && us <= f64::from(*range.end()))
        .then_some(us as i32)
}

fn read_info(fields: &Fields, cx: &App) -> (String, ProjectInfo) {
    let text = |input: &Entity<gpui::component::input::InputState>| {
        input.read(cx).value().trim().to_owned()
    };
    let info = &fields.info;
    (
        text(&info.author),
        ProjectInfo {
            title: text(&info.title),
            genre: text(&info.genre),
            text: info.text.read(cx).value().to_string(),
        },
    )
}

/// The MPE choices, with `current` for a field that shows none.
fn read_mpe(fields: &Fields, current: MpeSettings, cx: &App) -> MpeSettings {
    let project = &fields.project;
    let number = |choice, current| {
        selected_number(choice, cx)
            .and_then(|number| u8::try_from(number).ok())
            .unwrap_or(current)
    };
    let shown = project.mpe_mode.read(cx).selected_value();
    MpeSettings {
        mode: MpeMode::ALL
            .into_iter()
            .find(|mode| shown.is_some_and(|shown| shown == mpe_label(*mode)))
            .unwrap_or(current.mode),
        members: number(&project.mpe_members, current.members),
        bend_range: number(&project.mpe_bend_range, current.bend_range),
    }
}

/// Edits for the project and info tabs that differ from the project.
fn project_edits(fields: &Fields, tempo: Bpm, cx: &App) -> (Vec<Edit>, Option<TimeSignature>) {
    let project = AppState::global(cx).project.read(cx).project();
    let mut edits = Vec::new();
    if tempo != project.tempo {
        edits.push(Edit::SetTempo { tempo });
    }
    let (author, info) = read_info(fields, cx);
    if author != project.meta.author || info != project.meta.info {
        edits.push(Edit::SetProjectInfo { author, info });
    }
    let mpe = read_mpe(fields, project.mpe, cx);
    if mpe != project.mpe {
        edits.push(Edit::SetMpe { mpe });
    }
    let signature = selected_number(&fields.project.numerator, cx)
        .zip(selected_number(&fields.project.denominator, cx))
        .and_then(|(numerator, denominator)| {
            Some(TimeSignature {
                numerator: u8::try_from(numerator).ok()?,
                denominator: u8::try_from(denominator).ok()?,
            })
        })
        .filter(|signature| *signature != project.time_signature);
    (edits, signature)
}

fn apply_project(
    fields: &Fields,
    tempo: Bpm,
    cx: &mut App,
) -> Result<(), studio_state::StateError> {
    let (edits, signature) = project_edits(fields, tempo, cx);
    AppState::global(cx)
        .project
        .clone()
        .update(cx, |store, cx| {
            for edit in edits {
                store.apply(edit, cx)?;
            }
            if let Some(signature) = signature {
                store.set_time_signature(signature, cx)?;
            }
            Ok(())
        })
}

fn apply_autosave(fields: &Fields, cx: &App) -> std::io::Result<()> {
    let Some(minutes) = selected_number(&fields.autosave, cx) else {
        return Ok(());
    };
    let config = studio_utils::paths::config_dir().map_err(std::io::Error::other)?;
    if crate::autosave::interval_minutes(&config)? == minutes {
        return Ok(());
    }
    crate::autosave::set_interval_minutes(&config, minutes)
}

/// Checks every tab, then saves and closes. Nothing is written when a value
/// is invalid.
pub(super) fn apply(
    draft: &Entity<Draft>,
    fields: &Fields,
    workspace: &WeakEntity<Workspace>,
    window: &mut Window,
    cx: &mut App,
) {
    let state = draft.read(cx);
    let recording = state.recording;
    let debug_overlay = state.debug_overlay;
    let midi_inputs = (!state.midi_all).then(|| state.midi_selected.clone());
    if !recording.any() {
        error(window, NO_RECORDING, cx);
        return;
    }
    let Some(tempo) = parse_tempo(fields, cx) else {
        error(
            window,
            format!("{BAD_TEMPO} {TEMPO_MIN} {BAD_TEMPO_TO} {TEMPO_MAX}."),
            cx,
        );
        return;
    };
    let Some(record_offset_us) = parse_offset(fields, cx) else {
        error(window, BAD_OFFSET, cx);
        return;
    };
    let count_in_bars = selected_number(&fields.count_in_bars, cx)
        .and_then(|bars| u8::try_from(bars).ok())
        .filter(|bars| studio_state::COUNT_IN_BARS_RANGE.contains(bars));
    let mut audio = read_devices(&fields.devices, cx);
    audio.midi_inputs = midi_inputs;
    audio.record_offset_us = record_offset_us;
    if let Err(failure) = persist(&audio) {
        error(window, format!("{SAVE_FAILED} {failure}"), cx);
        return;
    }
    if let Err(failure) = apply_autosave(fields, cx) {
        error(window, format!("{AUTOSAVE_FAILED} {failure}"), cx);
    }
    if let Err(failure) = apply_project(fields, tempo, cx) {
        error(window, format!("{PROJECT_FAILED} {failure}"), cx);
    }
    let previous = audio::settings(cx);
    let restart = previous.device_name != audio.device_name
        || previous.sample_rate != audio.sample_rate
        || previous.buffer_frames != audio.buffer_frames;
    let selected = audio.midi_inputs.clone();
    audio::set_settings(audio, cx);
    window.close_dialog(cx);
    let _ = workspace.update(cx, |this, cx| {
        AppState::global(cx)
            .workspace
            .clone()
            .update(cx, |state, cx| {
                state.record_filter = recording;
                if let Some(bars) = count_in_bars {
                    state.count_in_bars = bars;
                }
                cx.notify();
            });
        this.select_midi(selected, cx);
        if this.overlay.shown() != debug_overlay {
            this.overlay.set_shown(debug_overlay, cx);
            cx.notify();
        }
        if restart {
            this.restart_audio(window, cx);
        }
    });
}
