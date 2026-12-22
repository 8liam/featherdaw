//! The pitch editor against a live project store and a synthesized voice.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::{Entity, TestAppContext, VisualTestContext};
use studio_core::{ChannelKind, ClipId, ClipSource, Scale, ScaleKind, Tick, clip_file};
use studio_media::edit::{AudioDoc, save_wav};
use studio_media::pitch::{NoteChange, clip_voice, detect};
use studio_state::{AppState, PitchSource, ProjectStore};

use super::config::RENDER;
use super::types::{Edge, PitchEditor, Voice};
use super::voice::{move_notes, step_notes, stretch_note};

const RATE: u32 = 44_100;

/// Two touching notes, A3 and C4, half a second each.
fn sung() -> AudioDoc {
    let half = RATE as usize / 2;
    let mut phase = 0.0_f32;
    let plane = (0..2 * half)
        .map(|frame| {
            let hz = if frame < half { 220.0 } else { 261.626 };
            phase = (phase + hz / RATE as f32).fract();
            // A few harmonics, so it is no bare sine.
            (1..=6)
                .map(|n| (phase * n as f32 * std::f32::consts::TAU).sin() / n as f32)
                .sum::<f32>()
                * 0.3
        })
        .collect();
    AudioDoc {
        sample_rate: RATE,
        planes: vec![plane],
    }
}

fn voice() -> Voice {
    let audio = sung();
    let doc = detect(&audio);
    assert_eq!(doc.notes.len(), 2, "{:?}", doc.notes);
    Voice::new("/vox.wav".into(), None, Arc::new(audio), doc)
}

fn targets(voice: &Voice) -> Vec<f32> {
    let notes = voice.doc.notes.iter();
    notes.map(|note| voice.doc.target(note)).collect()
}

#[test]
fn a_drag_snaps_to_the_scale_and_is_one_undo_step() {
    let mut voice = voice();
    let mut settings = voice.doc.settings;
    settings.scale = Scale {
        root: 0,
        kind: ScaleKind::Major,
    };
    voice.edit(|doc| doc.set_settings(settings)).unwrap();
    for keys in [0.4, 0.9, 1.3] {
        voice
            .drag(|doc| move_notes(doc, &[0].into(), 0, keys, false))
            .unwrap();
    }
    voice.commit();
    // A3 dragged up 1.3 semitones: B3 is the nearest key of C major.
    let moved = targets(&voice);
    assert!((moved[0] - 59.0).abs() < 1e-3, "{moved:?}");
    assert_eq!(voice.undo.len(), 2);

    voice
        .edit(|doc| move_notes(doc, &[0, 1].into(), 0, 0.3, true))
        .unwrap();
    let free = targets(&voice);
    assert!((free[0] - 59.3).abs() < 1e-3, "{free:?}");
    assert!((free[1] - moved[1] - 0.3).abs() < 1e-3, "{free:?}");
    voice
        .edit(|doc| step_notes(doc, &[0].into(), true))
        .unwrap();
    assert!((targets(&voice)[0] - 60.0).abs() < 1e-3);
    assert!(voice.undo() && voice.undo());
    assert_eq!(targets(&voice), moved);
    assert!(voice.redo());
    assert_eq!(targets(&voice), free);
    // A drag that ends where it began is no step.
    let steps = voice.undo.len();
    voice.drag(|_| Ok(())).unwrap();
    voice.commit();
    assert_eq!(voice.undo.len(), steps);
}

#[test]
fn an_edge_stops_at_its_neighbour() {
    let mut voice = voice();
    let min = voice.doc.min_frames();
    let last = voice.doc.notes[1].out_end;
    voice
        .edit(|doc| stretch_note(doc, 0, Edge::End, usize::MAX / 4))
        .unwrap();
    let notes = &voice.doc.notes;
    assert_eq!(notes[0].out_end, last - min);
    assert_eq!((notes[1].out_start, notes[1].out_end), (last - min, last));
    voice
        .edit(|doc| stretch_note(doc, 0, Edge::Start, usize::MAX / 4))
        .unwrap();
    let note = &voice.doc.notes[0];
    assert_eq!(note.out_end - note.out_start, min);
}

struct Rig<'a> {
    store: Entity<ProjectStore>,
    editor: Entity<PitchEditor>,
    clip: ClipId,
    wav: PathBuf,
    cx: &'a mut VisualTestContext,
}

/// The editor open on a clip of `vox.wav` in `dir`.
fn open<'a>(dir: &Path, cx: &'a mut TestAppContext) -> Rig<'a> {
    let wav = dir.join("vox.wav");
    save_wav(&sung(), &wav).unwrap();
    let (store, workspace) = cx.update(|cx| {
        gpui::init(cx);
        studio_ui::init(cx);
        studio_utils::paths::isolate_config_dir();
        AppState::init_demo(cx);
        let app = AppState::global(cx);
        (app.project.clone(), app.workspace.clone())
    });
    let clip = store.update(cx, |store, cx| {
        let frames = RATE as usize;
        store
            .place_audio_file(&wav, frames, RATE, Tick(0), "Place", cx)
            .unwrap()
    });
    let (editor, cx) = cx.add_window_view(|_, cx| PitchEditor::new(cx));
    let source = PitchSource {
        path: wav.clone(),
        clip: Some(clip),
    };
    workspace.update(cx, |state, cx| state.open_pitch_editor(source, cx));
    cx.run_until_parked();
    Rig {
        store,
        editor,
        clip,
        wav,
        cx,
    }
}

#[gpui::test]
fn a_render_goes_into_the_clip_and_leaves_the_source(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let rig = open(dir.path(), cx);
    let (store, clip, cx) = (rig.store, rig.clip, rig.cx);
    let source = std::fs::read(&rig.wav).unwrap();
    rig.editor.update(cx, |editor, cx| {
        assert!(editor.voice.is_some(), "{}", editor.status);
        assert!(editor.panel_title().ends_with("vox.wav"));
        editor.select_all(cx);
        editor.octave(true, cx);
        editor.render_to_project(cx);
        assert!(editor.busy);
    });
    cx.run_until_parked();
    let status = rig.editor.read_with(cx, |editor, _| editor.status.clone());
    let path = store.read_with(cx, |store, _| {
        clip_file(store.project(), clip).unwrap().1.to_path_buf()
    });
    assert_eq!(path, dir.path().join("vox tuned.wav"), "{status}");
    assert_eq!(std::fs::read(&rig.wav).unwrap(), source);
    let doc = detect(&studio_media::edit::load_audio(&path).unwrap());
    let sung: Vec<f32> = doc.notes.iter().map(|note| note.center.round()).collect();
    assert_eq!(sung, [69.0, 72.0]);
    store.update(cx, |store, cx| store.undo(cx));
    store.read_with(cx, |store, _| {
        assert_eq!(clip_file(store.project(), clip).unwrap().1, rig.wav);
    });
}

#[gpui::test]
fn saved_notes_open_again_and_follow_the_project(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let rig = open(dir.path(), cx);
    let (store, clip, wav, cx) = (rig.store, rig.clip, rig.wav, rig.cx);
    let shifts = |editor: &PitchEditor| {
        let notes = &editor.voice.as_ref().unwrap().doc.notes;
        notes.iter().map(|note| note.shift).collect::<Vec<f32>>()
    };
    let saved = |store: &ProjectStore| {
        store.project().pitch_edit(clip).map(|(edit, source)| {
            let notes = edit.sheet.notes.iter();
            let shifts: Vec<f32> = notes.map(|note| note.shift).collect();
            (shifts, source.path.clone())
        })
    };
    let history = store.read_with(cx, |store, _| store.history_len());
    assert_eq!(store.read_with(cx, |store, _| saved(store)), None);
    rig.editor.update(cx, |editor, cx| {
        editor.selection = [0].into();
        editor.octave(true, cx);
    });
    cx.run_until_parked();
    let edited = Some((vec![12.0, 0.0], wav.clone()));
    store.read_with(cx, |store, _| {
        assert_eq!(saved(store), edited);
        assert_eq!(store.history_len(), history + 1);
        assert!(store.is_dirty());
    });

    // The project's undo and redo reach the open notes.
    store.update(cx, |store, cx| store.undo(cx));
    cx.run_until_parked();
    assert_eq!(rig.editor.read_with(cx, |e, _| shifts(e)), [0.0, 0.0]);
    store.update(cx, |store, cx| store.redo(cx));
    cx.run_until_parked();
    assert_eq!(rig.editor.read_with(cx, |e, _| shifts(e)), [12.0, 0.0]);

    // Notes changed while a render runs are saved after it.
    rig.editor.update(cx, |editor, cx| {
        editor.render_to_project(cx);
        editor.selection = [1].into();
        editor.octave(false, cx);
    });
    cx.run_until_parked();
    let later = Some((vec![12.0, -12.0], wav.clone()));
    store.read_with(cx, |store, _| {
        let played = clip_file(store.project(), clip).unwrap().1;
        assert_eq!(played, dir.path().join("vox tuned.wav"));
        assert_eq!(saved(store), later);
    });

    // Opening the clip again shows the recording with its edits.
    let opened = store.read_with(cx, |store, _| clip_voice(store.project(), clip).unwrap().0);
    assert_eq!(opened, wav);
    let (editor, cx) = cx.add_window_view(|_, cx| PitchEditor::new(cx));
    let workspace = cx.update(|_, cx| AppState::global(cx).workspace.clone());
    let source = PitchSource {
        path: wav,
        clip: Some(clip),
    };
    workspace.update(cx, |state, cx| state.open_pitch_editor(source, cx));
    cx.run_until_parked();
    editor.read_with(cx, |editor, _| {
        assert_eq!(shifts(editor), [12.0, -12.0], "{}", editor.status);
        assert!(editor.voice.as_ref().unwrap().undo.is_empty());
    });
}

#[gpui::test]
fn notes_go_to_a_pattern_under_the_clip(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let rig = open(dir.path(), cx);
    let (store, cx) = (rig.store, rig.cx);
    let patterns = store.read_with(cx, |store, _| store.project().patterns.len());
    rig.editor.update(cx, |editor, cx| {
        editor.selection = [0].into();
        editor.step(true, cx);
        editor.export_pattern(cx);
    });
    store.read_with(cx, |store, _| {
        let project = store.project();
        assert_eq!(project.patterns.len(), patterns + 1);
        let pattern = project.patterns.last().unwrap();
        assert_eq!(pattern.name, "vox");
        let channel = project.channels.last().unwrap();
        assert!(!matches!(channel.kind, ChannelKind::AudioClip { .. }));
        let lane = pattern.lane(channel.id).unwrap();
        let keys: Vec<u8> = lane.notes.iter().map(|note| note.key).collect();
        assert_eq!(keys, [58, 60]);
        let clip = project.clip(rig.clip).unwrap();
        assert!(matches!(clip.source, ClipSource::Audio { .. }));
        assert!(lane.notes[1].start.0 + lane.notes[1].length.0 <= clip.length.0);
    });
}

#[gpui::test]
fn knobs_split_join_and_reset_edit_the_selection(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let rig = open(dir.path(), cx);
    rig.editor.update(rig.cx, |editor, cx| {
        let notes = |editor: &PitchEditor| editor.voice.as_ref().unwrap().doc.notes.clone();
        let clean = notes(editor);
        editor.split(0, None, cx);
        assert_eq!(notes(editor).len(), 3);
        assert_eq!(editor.selection, [0, 1].into());
        let quiet = NoteChange {
            gain_db: Some(-6.0),
            ..NoteChange::default()
        };
        editor.turn_notes(quiet, false, cx);
        editor.turn_notes(quiet, true, cx);
        let gains: Vec<f32> = notes(editor).iter().map(|note| note.gain_db).collect();
        assert_eq!(gains, [-6.0, -6.0, 0.0]);
        editor.join(cx);
        assert_eq!(notes(editor).len(), 2);
        editor.reset(cx);
        assert_eq!(notes(editor), clean);
        // Split, gain, join and reset are one step each.
        assert_eq!(editor.voice.as_ref().unwrap().undo.len(), 4);
        editor.undo(cx);
        editor.undo(cx);
        assert_eq!(notes(editor).len(), 3);
    });
    // The panel draws with notes and a selection.
    rig.cx.run_until_parked();
}

#[gpui::test]
fn selecting_a_note_leaves_the_render_button_in_place(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let rig = open(dir.path(), cx);
    let select = |notes: &[usize], cx: &mut VisualTestContext| {
        rig.editor.update(cx, |editor, cx| {
            editor.selection = notes.iter().copied().collect();
            cx.notify();
        });
        cx.run_until_parked();
        cx.debug_bounds(RENDER.0).unwrap()
    };
    let before = select(&[], rig.cx);
    assert_eq!(select(&[0], rig.cx), before);
    assert_eq!(select(&[0, 1], rig.cx), before);
}
