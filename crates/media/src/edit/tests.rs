use std::path::Path;

use super::*;

const RATE: u32 = 48_000;

fn ramp_doc(channels: usize, frames: usize) -> AudioDoc {
    AudioDoc {
        sample_rate: RATE,
        planes: (0..channels)
            .map(|channel| {
                (0..frames)
                    .map(|frame| (frame as f32 + 1.0) * if channel == 0 { 0.1 } else { -0.1 })
                    .collect()
            })
            .collect(),
    }
}

fn run(doc: &mut AudioDoc, ops: &[EditOp]) -> Result<Option<AudioDoc>, AudioEditError> {
    let mut clipboard = None;
    for op in ops {
        apply_op(doc, &mut clipboard, op)?;
    }
    Ok(clipboard)
}

fn range(start: usize, end: usize) -> FrameRange {
    FrameRange::new(start, end)
}

fn approx(left: &[f32], right: &[f32]) {
    assert_eq!(left.len(), right.len(), "{left:?} vs {right:?}");
    for (a, b) in left.iter().zip(right) {
        assert!((a - b).abs() < 1e-5, "{left:?} vs {right:?}");
    }
}

#[test]
fn cut_moves_the_range_to_the_clipboard() {
    let mut doc = ramp_doc(2, 5);
    let clip = run(&mut doc, &[EditOp::Cut { range: range(1, 3) }]).unwrap();
    approx(&doc.planes[0], &[0.1, 0.4, 0.5]);
    approx(&doc.planes[1], &[-0.1, -0.4, -0.5]);
    approx(&clip.unwrap().planes[0], &[0.2, 0.3]);
}

#[test]
fn copy_leaves_the_audio() {
    let mut doc = ramp_doc(1, 4);
    let before = doc.clone();
    let clip = run(&mut doc, &[EditOp::Copy { range: range(0, 2) }]).unwrap();
    assert_eq!(doc, before);
    approx(&clip.unwrap().planes[0], &[0.1, 0.2]);
}

#[test]
fn paste_inserts_and_works_at_the_end() {
    let mut doc = ramp_doc(1, 3);
    run(
        &mut doc,
        &[
            EditOp::Copy { range: range(0, 1) },
            EditOp::Paste { at: 3 },
            EditOp::Paste { at: 1 },
        ],
    )
    .unwrap();
    approx(&doc.planes[0], &[0.1, 0.1, 0.2, 0.3, 0.1]);
}

#[test]
fn paste_without_a_clipboard_fails() {
    let mut doc = ramp_doc(1, 3);
    let error = run(&mut doc, &[EditOp::Paste { at: 0 }]).unwrap_err();
    assert!(matches!(error, AudioEditError::EmptyClipboard));
}

#[test]
fn paste_matches_channel_counts() {
    let mono = ramp_doc(1, 2);
    let mut stereo = ramp_doc(2, 1);
    let mut clipboard = Some(mono);
    apply_op(&mut stereo, &mut clipboard, &EditOp::Paste { at: 0 }).unwrap();
    approx(&stereo.planes[0], &[0.1, 0.2, 0.1]);
    approx(&stereo.planes[1], &[0.1, 0.2, -0.1]);

    let mut mono = ramp_doc(1, 1);
    let mut clipboard = Some(ramp_doc(2, 1));
    apply_op(&mut mono, &mut clipboard, &EditOp::Paste { at: 1 }).unwrap();
    approx(&mono.planes[0], &[0.1, 0.0]);
}

#[test]
fn delete_and_trim() {
    let mut doc = ramp_doc(1, 5);
    run(&mut doc, &[EditOp::Delete { range: range(0, 2) }]).unwrap();
    approx(&doc.planes[0], &[0.3, 0.4, 0.5]);
    run(&mut doc, &[EditOp::Trim { range: range(1, 2) }]).unwrap();
    approx(&doc.planes[0], &[0.4]);
}

#[test]
fn deleting_everything_is_refused() {
    let mut doc = ramp_doc(1, 3);
    for op in [
        EditOp::Delete { range: range(0, 3) },
        EditOp::Cut { range: range(0, 3) },
    ] {
        let error = run(&mut doc, &[op]).unwrap_err();
        assert!(matches!(error, AudioEditError::WouldEmpty));
    }
    assert_eq!(doc.frames(), 3);
}

#[test]
fn silence_keeps_the_length() {
    let mut doc = ramp_doc(2, 4);
    run(&mut doc, &[EditOp::Silence { range: range(1, 3) }]).unwrap();
    approx(&doc.planes[0], &[0.1, 0.0, 0.0, 0.4]);
    approx(&doc.planes[1], &[-0.1, 0.0, 0.0, -0.4]);
}

#[test]
fn normalize_reaches_the_peak_and_leaves_silence() {
    let mut doc = ramp_doc(2, 4);
    run(
        &mut doc,
        &[EditOp::Normalize {
            range: range(0, 4),
            peak_db: None,
        }],
    )
    .unwrap();
    assert!((doc.peak() - 1.0).abs() < 1e-6);
    approx(&doc.planes[0], &[0.25, 0.5, 0.75, 1.0]);

    let mut half = ramp_doc(1, 2);
    run(
        &mut half,
        &[EditOp::Normalize {
            range: range(0, 2),
            peak_db: Some(-6.0206),
        }],
    )
    .unwrap();
    assert!((half.peak() - 0.5).abs() < 1e-4);

    let mut silent = AudioDoc::silent(RATE, 1, 8);
    run(
        &mut silent,
        &[EditOp::Normalize {
            range: range(0, 8),
            peak_db: None,
        }],
    )
    .unwrap();
    assert!(silent.planes[0].iter().all(|sample| *sample == 0.0));
}

#[test]
fn reverse_flips_only_the_range() {
    let mut doc = ramp_doc(1, 4);
    run(&mut doc, &[EditOp::Reverse { range: range(1, 4) }]).unwrap();
    approx(&doc.planes[0], &[0.1, 0.4, 0.3, 0.2]);
}

#[test]
fn fades_ramp_linearly() {
    let mut doc = AudioDoc {
        sample_rate: RATE,
        planes: vec![vec![1.0; 5]],
    };
    run(&mut doc, &[EditOp::FadeIn { range: range(0, 5) }]).unwrap();
    approx(&doc.planes[0], &[0.0, 0.25, 0.5, 0.75, 1.0]);
    let mut doc = AudioDoc {
        sample_rate: RATE,
        planes: vec![vec![1.0; 5]],
    };
    run(&mut doc, &[EditOp::FadeOut { range: range(1, 4) }]).unwrap();
    approx(&doc.planes[0], &[1.0, 1.0, 0.5, 0.0, 1.0]);
}

#[test]
fn gain_scales_in_decibels() {
    let mut doc = ramp_doc(1, 2);
    run(
        &mut doc,
        &[EditOp::Gain {
            range: range(0, 2),
            db: 20.0,
        }],
    )
    .unwrap();
    approx(&doc.planes[0], &[1.0, 2.0]);
    let error = run(
        &mut doc,
        &[EditOp::Gain {
            range: range(0, 1),
            db: f32::NAN,
        }],
    )
    .unwrap_err();
    assert!(matches!(error, AudioEditError::Level(_)));
}

#[test]
fn insert_silence_lengthens() {
    let mut doc = ramp_doc(2, 2);
    run(&mut doc, &[EditOp::InsertSilence { at: 1, frames: 2 }]).unwrap();
    approx(&doc.planes[0], &[0.1, 0.0, 0.0, 0.2]);
    assert_eq!(doc.planes[1].len(), 4);
    run(&mut doc, &[EditOp::InsertSilence { at: 4, frames: 1 }]).unwrap();
    assert_eq!(doc.frames(), 5);
}

#[test]
fn bad_ranges_and_positions_change_nothing() {
    let mut doc = ramp_doc(1, 4);
    let before = doc.clone();
    for op in [
        EditOp::Silence { range: range(2, 2) },
        EditOp::Silence { range: range(3, 1) },
        EditOp::Reverse { range: range(0, 5) },
        EditOp::Trim { range: range(4, 9) },
    ] {
        let error = run(&mut doc, &[op]).unwrap_err();
        assert!(matches!(error, AudioEditError::Range { .. }), "{op:?}");
    }
    let error = run(&mut doc, &[EditOp::InsertSilence { at: 5, frames: 1 }]).unwrap_err();
    assert!(matches!(
        error,
        AudioEditError::Position { at: 5, frames: 4 }
    ));
    assert_eq!(doc, before);
}

#[test]
fn undo_redo_and_a_new_edit_drops_redo() {
    let mut session = EditSession::new(ramp_doc(1, 4), None);
    assert!(!session.can_undo());
    session
        .apply(&EditOp::Delete { range: range(0, 1) })
        .unwrap();
    session
        .apply(&EditOp::Reverse { range: range(0, 3) })
        .unwrap();
    approx(&session.doc().planes[0], &[0.4, 0.3, 0.2]);
    session.undo().unwrap();
    approx(&session.doc().planes[0], &[0.2, 0.3, 0.4]);
    session.redo().unwrap();
    approx(&session.doc().planes[0], &[0.4, 0.3, 0.2]);
    session.undo().unwrap();
    session.undo().unwrap();
    approx(&session.doc().planes[0], &[0.1, 0.2, 0.3, 0.4]);
    assert!(matches!(session.undo(), Err(AudioEditError::NoHistory(_))));
    session.redo().unwrap();
    assert!(session.can_redo());
    session
        .apply(&EditOp::Silence { range: range(0, 1) })
        .unwrap();
    assert!(!session.can_redo());
    approx(&session.doc().planes[0], &[0.0, 0.3, 0.4]);
}

#[test]
fn copy_records_no_step_and_failed_edits_keep_history() {
    let mut session = EditSession::new(ramp_doc(1, 4), None);
    session.apply(&EditOp::Copy { range: range(0, 2) }).unwrap();
    assert!(!session.can_undo());
    assert!(session.has_clipboard());
    assert!(
        session
            .apply(&EditOp::Delete { range: range(0, 9) })
            .is_err()
    );
    assert!(!session.can_undo());
    assert!(!session.is_dirty());
}

fn write_source(dir: &Path, doc: &AudioDoc) -> std::path::PathBuf {
    let path = dir.join("source.wav");
    save_wav(doc, &path).unwrap();
    path
}

#[test]
fn save_as_round_trips_and_keeps_the_rate() {
    let dir = tempfile::tempdir().unwrap();
    let mut doc = ramp_doc(2, 64);
    doc.sample_rate = 44_100;
    let source = write_source(dir.path(), &doc);
    let mut session = EditSession::open(&source).unwrap();
    assert_eq!(session.doc().sample_rate, 44_100);
    approx(&session.doc().planes[1], &doc.planes[1]);
    session
        .apply(&EditOp::Reverse {
            range: session.doc().all(),
        })
        .unwrap();
    assert!(session.is_dirty());
    let output = dir.path().join("edited.wav");
    let report = session.save_as(&output, false).unwrap();
    assert!(!session.is_dirty());
    assert_eq!(report.frames, 64);
    assert_eq!(report.channels, 2);
    let reread = load_audio(&output).unwrap();
    assert_eq!(reread.sample_rate, 44_100);
    let mut reversed = doc.planes[0].clone();
    reversed.reverse();
    approx(&reread.planes[0], &reversed);
    // The source is untouched.
    approx(&load_audio(&source).unwrap().planes[0], &doc.planes[0]);
}

#[test]
fn saving_over_the_source_needs_overwrite() {
    let dir = tempfile::tempdir().unwrap();
    let doc = ramp_doc(1, 8);
    let source = write_source(dir.path(), &doc);
    let mut session = EditSession::open(&source).unwrap();
    session
        .apply(&EditOp::Silence { range: range(0, 8) })
        .unwrap();
    let sneaky = dir.path().join(".").join("source.wav");
    let error = session.save_as(&sneaky, false).unwrap_err();
    assert!(matches!(error, AudioEditError::OverwriteSource(_)));
    approx(&load_audio(&source).unwrap().planes[0], &doc.planes[0]);
    session.save_as(&source, true).unwrap();
    assert_eq!(load_audio(&source).unwrap().peak(), 0.0);
}

#[test]
fn outputs_must_be_absolute_wav_paths() {
    for path in ["relative.wav", "/tmp/out.mp3"] {
        let error = check_output(None, Path::new(path), false).unwrap_err();
        assert!(matches!(error, AudioEditError::OutputPath(_)));
    }
}

#[test]
fn edit_file_runs_ops_in_order() {
    let dir = tempfile::tempdir().unwrap();
    let source = write_source(dir.path(), &ramp_doc(1, 4));
    let output = dir.path().join("out.wav");
    let report = edit_file(
        &source,
        &output,
        &[
            EditOp::Cut { range: range(0, 1) },
            EditOp::Paste { at: 3 },
            EditOp::InsertSilence { at: 0, frames: 2 },
        ],
        false,
    )
    .unwrap();
    assert_eq!(report.frames, 6);
    approx(
        &load_audio(&output).unwrap().planes[0],
        &[0.0, 0.0, 0.2, 0.3, 0.4, 0.1],
    );
    let failed = dir.path().join("failed.wav");
    assert!(edit_file(&source, &failed, &[EditOp::Paste { at: 0 }], false).is_err());
    assert!(!failed.exists());
}

#[test]
fn ops_parse_from_json() {
    let op: EditOp =
        serde_json::from_str(r#"{"op": "gain", "range": {"start": 0, "end": 10}, "db": -3.0}"#)
            .unwrap();
    assert_eq!(
        op,
        EditOp::Gain {
            range: range(0, 10),
            db: -3.0
        }
    );
}

/// A held 440 Hz tone with a click every quarter second, as two planes.
fn tone_and_clicks() -> [Vec<f32>; 2] {
    let frames = RATE as usize;
    let tone = (0..frames)
        .map(|n| 0.3 * (std::f32::consts::TAU * 440.0 * n as f32 / RATE as f32).sin())
        .collect();
    let clicks = (0..frames)
        .map(|n| match n % (RATE as usize / 4) {
            at @ 0..48 if n > 0 => {
                0.8 * (1.0 - at as f32 / 48.0) * if at % 2 == 0 { 1.0 } else { -1.0 }
            }
            _ => 0.0,
        })
        .collect();
    [tone, clicks]
}

fn energy(samples: &[f32]) -> f32 {
    samples.iter().map(|sample| sample * sample).sum()
}

fn difference(left: &[f32], right: &[f32]) -> Vec<f32> {
    left.iter().zip(right).map(|(a, b)| a - b).collect()
}

#[test]
fn harmonic_and_percussive_parts_separate_and_sum_to_the_source() {
    let [tone, clicks] = tone_and_clicks();
    let mixed: Vec<f32> = tone.iter().zip(&clicks).map(|(a, b)| a + b).collect();
    let part = |part| {
        let mut doc = AudioDoc {
            sample_rate: RATE,
            planes: vec![mixed.clone()],
        };
        let range = doc.all();
        run(&mut doc, &[EditOp::Isolate { range, part }]).unwrap();
        doc.planes.remove(0)
    };
    let (harmonic, percussive) = (part(IsolatePart::Harmonic), part(IsolatePart::Percussive));
    assert!(energy(&difference(&harmonic, &tone)) < 0.05 * energy(&tone));
    assert!(energy(&difference(&percussive, &clicks)) < 0.3 * energy(&clicks));
    let sum: Vec<f32> = harmonic
        .iter()
        .zip(&percussive)
        .map(|(a, b)| a + b)
        .collect();
    approx(&sum, &mixed);
}

#[test]
fn mid_and_side_split_a_stereo_file_only() {
    let mut doc = AudioDoc {
        sample_rate: RATE,
        planes: vec![vec![0.6, 0.2], vec![0.2, 0.2]],
    };
    let mut mid = doc.clone();
    let range = doc.all();
    let isolate = |part| [EditOp::Isolate { range, part }];
    run(&mut mid, &isolate(IsolatePart::Mid)).unwrap();
    approx(&mid.planes[0], &[0.4, 0.2]);
    assert_eq!(mid.planes[0], mid.planes[1]);
    run(&mut doc, &isolate(IsolatePart::Side)).unwrap();
    approx(&doc.planes[0], &[0.2, 0.0]);
    approx(&doc.planes[1], &[-0.2, 0.0]);
    let mut mono = ramp_doc(1, 2);
    assert!(matches!(
        run(&mut mono, &isolate(IsolatePart::Mid)),
        Err(AudioEditError::NotStereo(1))
    ));
}
