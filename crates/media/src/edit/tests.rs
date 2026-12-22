use std::f32::consts::TAU;
use std::path::Path;

use studio_core::FadeCurve;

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
    let mut memory = EditMemory::default();
    for op in ops {
        apply_op(doc, &mut memory, op)?;
    }
    Ok(memory.clipboard)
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
    let mut memory = EditMemory {
        clipboard: Some(mono),
        noise: None,
    };
    apply_op(&mut stereo, &mut memory, &EditOp::Paste { at: 0 }).unwrap();
    approx(&stereo.planes[0], &[0.1, 0.2, 0.1]);
    approx(&stereo.planes[1], &[0.1, 0.2, -0.1]);

    let mut mono = ramp_doc(1, 1);
    let mut memory = EditMemory {
        clipboard: Some(ramp_doc(2, 1)),
        noise: None,
    };
    apply_op(&mut mono, &mut memory, &EditOp::Paste { at: 1 }).unwrap();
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
    run(
        &mut doc,
        &[EditOp::FadeIn {
            range: range(0, 5),
            curve: FadeCurve::Linear,
        }],
    )
    .unwrap();
    approx(&doc.planes[0], &[0.0, 0.25, 0.5, 0.75, 1.0]);
    let mut doc = AudioDoc {
        sample_rate: RATE,
        planes: vec![vec![1.0; 5]],
    };
    run(
        &mut doc,
        &[EditOp::FadeOut {
            range: range(1, 4),
            curve: FadeCurve::Linear,
        }],
    )
    .unwrap();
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

const EVERY_CURVE: [FadeCurve; 5] = [
    FadeCurve::Linear,
    FadeCurve::EqualPower,
    FadeCurve::Exponential,
    FadeCurve::Logarithmic,
    FadeCurve::SCurve,
];

/// White noise in -1 to 1 from a fixed seed.
fn noise(frames: usize, seed: u64) -> Vec<f32> {
    let mut state = seed;
    (0..frames)
        .map(|_| {
            // Xorshift.
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 40) as f32 / (1_u32 << 23) as f32 - 1.0
        })
        .collect()
}

fn tone(frames: usize, hz: f32, level: f32) -> Vec<f32> {
    (0..frames)
        .map(|frame| (TAU * hz * (frame as f64 / f64::from(RATE)).fract() as f32).sin() * level)
        .collect()
}

fn mono(plane: Vec<f32>) -> AudioDoc {
    AudioDoc {
        sample_rate: RATE,
        planes: vec![plane],
    }
}

fn rms(samples: &[f32]) -> f32 {
    let sum: f64 = samples.iter().map(|s| f64::from(*s).powi(2)).sum();
    (sum / samples.len() as f64).sqrt() as f32
}

fn db(ratio: f32) -> f32 {
    20.0 * ratio.log10()
}

fn bits(doc: &AudioDoc) -> Vec<Vec<u32>> {
    doc.planes
        .iter()
        .map(|plane| plane.iter().map(|sample| sample.to_bits()).collect())
        .collect()
}

/// The level of the `hz` part of `samples`, and what is left without it.
fn split_tone(samples: &[f32], hz: f32) -> (f32, Vec<f32>) {
    let (sine, cosine) = (tone(samples.len(), hz, 1.0), {
        let step = std::f64::consts::TAU * f64::from(hz) / f64::from(RATE);
        (0..samples.len())
            .map(|frame| (step * frame as f64).cos() as f32)
            .collect::<Vec<_>>()
    });
    let project = |wave: &[f32]| {
        let sum: f64 = samples
            .iter()
            .zip(wave)
            .map(|(a, b)| f64::from(*a) * f64::from(*b))
            .sum();
        (2.0 * sum / samples.len() as f64) as f32
    };
    let (a, b) = (project(&sine), project(&cosine));
    let rest = samples
        .iter()
        .zip(sine.iter().zip(&cosine))
        .map(|(sample, (s, c))| sample - a * s - b * c)
        .collect();
    (a.hypot(b), rest)
}

#[test]
fn normalize_hits_peak_and_loudness_targets() {
    let mut plane = tone(RATE as usize * 2, 997.0, 0.2);
    plane.extend(tone(RATE as usize, 440.0, 0.05));
    for target in [-0.3, -3.0, -12.0] {
        let mut doc = mono(plane.clone());
        let all = doc.all();
        let op = EditOp::Normalize {
            range: all,
            peak_db: Some(target),
        };
        run(&mut doc, &[op]).unwrap();
        assert!((db(doc.peak()) - target).abs() < 0.1, "{target} dBFS");
    }
    for lufs in [-14.0, -23.0] {
        let mut doc = AudioDoc {
            sample_rate: RATE,
            planes: vec![plane.clone(), plane.clone()],
        };
        let all = doc.all();
        run(&mut doc, &[EditOp::NormalizeLoudness { range: all, lufs }]).unwrap();
        let measured =
            crate::integrated_loudness_channels(&[&doc.planes[0], &doc.planes[1]], RATE).unwrap();
        assert!((measured - lufs).abs() < 0.1, "{measured} for {lufs} LUFS");
    }
}

#[test]
fn loudness_of_a_short_or_silent_range_is_refused() {
    for mut doc in [
        mono(tone(1000, 440.0, 0.5)),
        AudioDoc::silent(RATE, 1, RATE as usize),
    ] {
        let range = doc.all();
        let error = run(
            &mut doc,
            &[EditOp::NormalizeLoudness { range, lufs: -14.0 }],
        )
        .unwrap_err();
        assert!(matches!(error, AudioEditError::NoLoudness));
    }
}

#[test]
fn every_fade_curve_is_exact_at_both_ends() {
    for curve in EVERY_CURVE {
        let source = 0.734_f32;
        for frames in [2, 3, 1000, 48_001] {
            let mut up = mono(vec![source; frames + 2]);
            let mut down = up.clone();
            let range = range(1, frames + 1);
            run(&mut up, &[EditOp::FadeIn { range, curve }]).unwrap();
            run(&mut down, &[EditOp::FadeOut { range, curve }]).unwrap();
            let (up, down) = (&up.planes[0], &down.planes[0]);
            assert_eq!((up[0], down[0]), (source, source));
            assert_eq!((up[1], up[frames]), (0.0, source), "{curve:?} {frames}");
            assert_eq!((down[1], down[frames]), (source, 0.0), "{curve:?} {frames}");
            assert_eq!((up[frames + 1], down[frames + 1]), (source, source));
            assert!(up[1..=frames].windows(2).all(|pair| pair[0] <= pair[1]));
        }
    }
}

#[test]
fn dc_removal_centers_each_channel() {
    let shifted = |offset: f32| {
        tone(RATE as usize, 100.0, 0.25)
            .into_iter()
            .map(|sample| sample + offset)
            .collect::<Vec<_>>()
    };
    let mut doc = AudioDoc {
        sample_rate: RATE,
        planes: vec![shifted(0.2), shifted(-0.1)],
    };
    let range = doc.all();
    run(&mut doc, &[EditOp::RemoveDc { range }]).unwrap();
    for plane in &doc.planes {
        let mean = plane.iter().map(|s| f64::from(*s)).sum::<f64>() / plane.len() as f64;
        assert!(mean.abs() < 1e-6, "{mean}");
        assert!((rms(plane) - 0.25 / 2.0_f32.sqrt()).abs() < 1e-3);
    }
}

/// The largest step between neighboring frames of `plane`.
fn largest_step(plane: &[f32]) -> f32 {
    plane
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .fold(0.0, f32::max)
}

#[test]
fn a_crossfaded_loop_joins_without_a_jump() {
    // 333 Hz does not fit either loop, so the plain jump clicks.
    let source = tone(20_000, 333.0, 0.8);
    let smooth = largest_step(&source);

    let mut doc = mono(source.clone());
    let sustain = range(5_000, 15_000);
    assert!((source[14_999] - source[5_000]).abs() > smooth * 4.0);
    run(
        &mut doc,
        &[EditOp::CrossfadeLoop {
            range: sustain,
            fade: 1_000,
        }],
    )
    .unwrap();
    let plane = &doc.planes[0];
    assert_eq!(plane.len(), source.len());
    assert_eq!(plane[..14_000], source[..14_000]);
    assert_eq!(plane[15_000..], source[15_000..]);
    // The last looped frame is the one right before the loop start.
    assert_eq!(plane[14_999], source[4_999]);
    let joined = [&plane[5_000..15_000], &plane[5_000..5_010]].concat();
    assert!(largest_step(&joined) < smooth * 1.5);

    // A loop over the whole file has no lead-in and gets shorter instead.
    let mut doc = mono(source.clone());
    let whole = doc.all();
    run(
        &mut doc,
        &[EditOp::CrossfadeLoop {
            range: whole,
            fade: 1_000,
        }],
    )
    .unwrap();
    let plane = &doc.planes[0];
    assert_eq!(plane.len(), 19_000);
    let joined = [&plane[..], &plane[..10]].concat();
    assert!(largest_step(&joined) < smooth * 1.5);

    for (range, fade) in [(sustain, 0), (sustain, 5_001), (range(100, 9_000), 101)] {
        let mut doc = mono(source.clone());
        let error = run(&mut doc, &[EditOp::CrossfadeLoop { range, fade }]).unwrap_err();
        assert!(matches!(error, AudioEditError::LoopFade { .. }));
        assert_eq!(doc.planes[0], source);
    }
}

#[test]
fn noise_reduction_drops_noise_and_keeps_the_tone() {
    let second = RATE as usize;
    let hiss: Vec<f32> = noise(4 * second, 0x9E37_79B9_7F4A_7C15)
        .into_iter()
        .map(|sample| sample * 0.05)
        .collect();
    // On a bin, between bins, low and high.
    for hz in [100.0, 440.0, 1_000.0, 1_007.0, 9_000.0] {
        let mut plane = hiss.clone();
        for (sample, tone) in plane[second..].iter_mut().zip(tone(3 * second, hz, 0.5)) {
            *sample += tone;
        }
        let mut doc = mono(plane);
        let steady = second + second / 2..3 * second + second / 2;
        let (level, rest) = split_tone(&doc.planes[0][steady.clone()], hz);
        run(
            &mut doc,
            &[
                EditOp::LearnNoise {
                    range: range(0, second),
                },
                EditOp::ReduceNoise {
                    range: range(0, 4 * second),
                    amount: DEFAULT_NOISE_AMOUNT,
                },
            ],
        )
        .unwrap();
        let (cleaned, left) = split_tone(&doc.planes[0][steady], hz);
        let kept = db(cleaned / level);
        let under_tone = db(rms(&rest) / rms(&left));
        let alone = db(rms(&hiss[..second]) / rms(&doc.planes[0][..second]));
        eprintln!(
            "{hz} Hz: tone {kept:+.2} dB, noise -{under_tone:.1} dB under it, -{alone:.1} dB alone"
        );
        assert!(kept.abs() < 1.0, "tone at {hz} Hz moved {kept} dB");
        assert!(under_tone >= 10.0, "noise fell only {under_tone} dB");
        assert!(alone >= 10.0, "noise fell only {alone} dB");
    }
}

#[test]
fn an_amount_of_zero_changes_nothing_audible_and_ranges_stay_inside() {
    let source = noise(30_000, 7);
    let mut doc = mono(source.clone());
    run(
        &mut doc,
        &[
            EditOp::LearnNoise {
                range: range(0, 10_000),
            },
            EditOp::ReduceNoise {
                range: range(9_000, 20_001),
                amount: 0.0,
            },
        ],
    )
    .unwrap();
    let plane = &doc.planes[0];
    assert_eq!(plane[..9_000], source[..9_000]);
    assert_eq!(plane[20_001..], source[20_001..]);
    approx(plane, &source);
}

#[test]
fn noise_reduction_needs_a_profile_and_a_valid_amount() {
    let mut doc = mono(noise(10_000, 3));
    let all = doc.all();
    let reduce = |amount| EditOp::ReduceNoise { range: all, amount };
    assert!(matches!(
        run(&mut doc, &[reduce(0.5)]),
        Err(AudioEditError::NoNoiseProfile)
    ));
    let learn = EditOp::LearnNoise { range: all };
    for amount in [-0.1, 1.1, f32::NAN] {
        assert!(matches!(
            run(&mut doc, &[learn, reduce(amount)]),
            Err(AudioEditError::NoiseAmount(_))
        ));
    }
    assert!(matches!(
        run(
            &mut doc,
            &[EditOp::LearnNoise {
                range: range(0, NOISE_WINDOW - 1)
            }]
        ),
        Err(AudioEditError::NoiseTooShort { .. })
    ));
}

#[test]
fn undo_and_redo_of_every_op_are_bit_exact() {
    let frames = 24_000;
    let start = AudioDoc {
        sample_rate: RATE,
        planes: vec![noise(frames, 11), noise(frames, 12)],
    };
    let part = range(3_001, 15_007);
    let curve = FadeCurve::SCurve;
    let ops = [
        EditOp::Cut { range: part },
        EditOp::Copy {
            range: range(0, 500),
        },
        EditOp::Paste { at: 777 },
        EditOp::Delete {
            range: range(5, 99),
        },
        EditOp::Silence {
            range: range(10, 2_000),
        },
        EditOp::InsertSilence {
            at: 1_234,
            frames: 30_000,
        },
        EditOp::LearnNoise { range: part },
        EditOp::ReduceNoise {
            range: part,
            amount: 1.0,
        },
        EditOp::Normalize {
            range: part,
            peak_db: Some(-1.0),
        },
        EditOp::NormalizeLoudness {
            range: range(0, 40_000),
            lufs: -14.0,
        },
        EditOp::RemoveDc { range: part },
        EditOp::Reverse { range: part },
        EditOp::FadeIn { range: part, curve },
        EditOp::FadeOut { range: part, curve },
        EditOp::Gain {
            range: part,
            db: -7.3,
        },
        EditOp::CrossfadeLoop {
            range: part,
            fade: 512,
        },
        EditOp::CrossfadeLoop {
            range: range(0, 9_000),
            fade: 512,
        },
        EditOp::Trim { range: part },
    ];
    let mut session = EditSession::new(start, None);
    let mut states = vec![bits(session.doc())];
    for op in ops {
        session.apply(&op).unwrap();
        if op.changes_audio() {
            states.push(bits(session.doc()));
        }
    }
    for state in states.iter().rev().skip(1) {
        session.undo().unwrap();
        assert!(bits(session.doc()) == *state);
    }
    assert!(!session.can_undo());
    for state in states.iter().skip(1) {
        session.redo().unwrap();
        assert!(bits(session.doc()) == *state);
    }
    assert!(!session.can_redo());
}

#[test]
fn a_step_holds_only_the_frames_it_changed() {
    let mut session = EditSession::new(AudioDoc::silent(RATE, 2, 1_000_000), None);
    session
        .apply(&EditOp::Gain {
            range: range(10, 20),
            db: 1.0,
        })
        .unwrap();
    assert_eq!(session.history_samples(), 20);
}

#[test]
fn inserting_audio_keeps_the_clipboard() {
    let mut session = EditSession::new(ramp_doc(1, 3), None);
    session.apply(&EditOp::Copy { range: range(0, 1) }).unwrap();
    session.insert(mono(vec![0.9; 2]), 1).unwrap();
    approx(&session.doc().planes[0], &[0.1, 0.9, 0.9, 0.2, 0.3]);
    session.apply(&EditOp::Paste { at: 0 }).unwrap();
    approx(&session.doc().planes[0][..2], &[0.1, 0.1]);
    session.undo().unwrap();
    session.undo().unwrap();
    approx(&session.doc().planes[0], &[0.1, 0.2, 0.3]);
}

#[test]
fn positions_snap_to_zero_crossings_nearby() {
    // 100 Hz crosses zero every 240 frames at 48 kHz.
    let doc = mono(tone(4_800, 100.0, 0.5));
    let at = doc.zero_crossing(1_000);
    assert!(at.abs_diff(960) <= 1, "{at}");
    let snapped = doc.snap_range(range(500, 1_400));
    assert!(snapped.start.abs_diff(480) <= 1 && snapped.end.abs_diff(1_440) <= 1);
    // Both ends on one crossing would leave nothing.
    assert_eq!(doc.snap_range(range(950, 970)), range(950, 970));
    // Too far away, or past the end.
    let offset = mono(vec![0.5; 4_800]);
    assert_eq!(offset.zero_crossing(2_000), 2_000);
    assert_eq!(doc.zero_crossing(4_801), 4_801);
    let op = EditOp::Delete {
        range: range(500, 1_400),
    };
    assert_eq!(op.snapped(&doc), EditOp::Delete { range: snapped });
}

#[test]
fn edited_copies_are_numbered_and_never_reuse_a_name() {
    let dir = tempfile::tempdir().unwrap();
    let named = |name: &str| dir.path().join(name);
    let first = unused_output(dir.path(), Path::new("/kits/Kick.wav")).unwrap();
    assert_eq!(first, named("Kick edit.wav"));
    std::fs::write(&first, b"x").unwrap();
    for source in ["/kits/Kick.flac", "Kick edit.wav", "Kick edit 7.wav"] {
        let next = unused_output(dir.path(), Path::new(source)).unwrap();
        assert_eq!(next, named("Kick edit 2.wav"), "{source}");
    }
    let other = unused_output(dir.path(), Path::new("Vox editor.wav")).unwrap();
    assert_eq!(other, named("Vox editor edit.wav"));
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
