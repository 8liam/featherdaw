#![allow(clippy::panic, reason = "test")]

//! Converting an audio clip to notes, from the clip menu's action on.

use std::path::Path;

use studio_control::{Applied, Command, ControlError, MidiModeSpec, Response, ScaleSpec, apply};
use studio_core::{ClipId, PatternId};
use studio_state::actions::request_convert_to_midi;

use super::super::types::{MidiChoice, MidiPlayOn};
use super::*;

/// Puts the bundled break on the playlist.
fn place_break(app: &mut Harness<'_>) -> ClipId {
    let sample = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/packs/Loops/Break - 140 BPM.wav")
        .canonicalize()
        .unwrap();
    app.cx.update(|_, cx| {
        let store = AppState::global(cx).project.clone();
        store.update(cx, |store, cx| {
            let command: Command = serde_json::from_value(serde_json::json!({
                "op": "place_audio_clip", "start": 0, "sample": sample,
                "track": store.project().playlist.tracks[0].id,
            }))
            .unwrap();
            let placed = store.apply_with(
                |project| {
                    let Applied { response, undo } = apply(project, command)?;
                    let undo = undo.map(|undo| (undo.label, undo.inverse));
                    Ok::<_, ControlError>((response, undo))
                },
                cx,
            );
            match placed {
                Ok(Response::AudioClipPlaced { clip, .. }) => clip,
                other => panic!("not placed: {other:?}"),
            }
        })
    })
}

#[gpui::test]
fn the_clip_action_opens_the_conversion_options(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    let clip = place_break(&mut app);
    // The action goes to the active window.
    app.cx.update(|window, _| window.activate_window());
    app.settle();
    app.cx.update(|_, cx| request_convert_to_midi(clip, cx));
    app.settle();
    assert!(app.cx.update(|window, cx| window.has_active_dialog(cx)));
}

#[gpui::test]
fn a_drum_clip_becomes_a_pattern_in_one_undo_step(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    let clip = place_break(&mut app);
    let (history, patterns) = (app.history_len(), pattern_count(&mut app));
    let choice = MidiChoice {
        mode: MidiModeSpec::Drums,
        ..MidiChoice::default()
    };
    let workspace = app.workspace.clone();
    app.cx.update(|window, cx| {
        workspace.update(cx, |this, cx| {
            this.start_midi_conversion(clip, choice, window, cx);
        });
    });
    app.settle();
    assert_eq!(app.history_len(), history + 1);
    assert_eq!(pattern_count(&mut app), patterns + 1);
    // The pattern it wrote is the one shown.
    let notes = app.cx.update(|_, cx| {
        let state = AppState::global(cx);
        let current = state.workspace.read(cx).current_pattern;
        let project = state.project.read(cx).project();
        let lanes = &project.pattern(current).unwrap().lanes;
        lanes.iter().map(|lane| lane.notes.len()).sum::<usize>()
    });
    assert!(notes > 0);
}

fn pattern_count(app: &mut Harness<'_>) -> usize {
    app.cx.update(|_, cx| {
        let project = AppState::global(cx).project.read(cx).project();
        project.patterns.len()
    })
}

#[gpui::test]
fn only_the_options_of_the_mode_are_sent(cx: &mut TestAppContext) {
    let app = launch(cx);
    let choice = MidiChoice {
        mode: MidiModeSpec::Drums,
        bends: true,
        voices: Some(3),
        min_note_ms: Some(120.0),
        sensitivity: Some(0.8),
        scale: Some(ScaleSpec::Minor),
        root: 9,
        play_on: MidiPlayOn::New,
        ..MidiChoice::default()
    };
    app.cx.update(|_, cx| {
        let project = AppState::global(cx).project.read(cx).project();
        let spec = |choice: MidiChoice| choice.spec(ClipId(1), project, PatternId(1), None);
        let drums = spec(choice);
        assert_eq!(drums.sensitivity, Some(0.8));
        assert_eq!((drums.voices, drums.min_note_ms), (None, None));
        assert_eq!((drums.scale, drums.root, drums.bends), (None, None, false));
        assert_eq!(
            (drums.pattern, drums.channel, drums.kick),
            (None, None, None)
        );
        let melody = spec(MidiChoice {
            mode: MidiModeSpec::Melodic,
            ..choice
        });
        assert_eq!((melody.voices, melody.sensitivity), (None, None));
        assert_eq!(melody.min_note_ms, Some(120.0));
        assert_eq!((melody.root, melody.bends), (Some(9), true));
    });
}
