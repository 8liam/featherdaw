#![allow(clippy::unwrap_used, reason = "test")]

use std::f64::consts::TAU;

use studio_core::{Scale, ScaleKind};

use super::detect::hz_of;
use super::*;
use crate::edit::{AudioDoc, AudioEditError, load_audio, save_wav};

const RATE: u32 = 48_000;
/// Formants of an "ah": centre and bandwidth in Hz.
const FORMANTS: [(f64, f64); 4] = [
    (730.0, 90.0),
    (1_090.0, 110.0),
    (2_440.0, 160.0),
    (3_500.0, 220.0),
];
/// Harmonics up to here are heard as the vowel.
const VOWEL_HZ: f64 = 4_500.0;

/// Level and phase the vocal tract gives a frequency.
fn tract(hz: f64) -> (f64, f64) {
    FORMANTS
        .iter()
        .map(|(center, width)| {
            let (re, im) = (1.0 - (hz / center).powi(2), hz * width / center.powi(2));
            (1.0 / re.hypot(im), -im.atan2(re))
        })
        // The voice itself falls by 6 dB per octave.
        .fold((100.0 / hz, 0.0), |(a, p), (gain, phase)| {
            (a * gain, p + phase)
        })
}

/// A sung vowel following `key` (in MIDI keys, by seconds), `None` for a
/// rest.
fn sing(seconds: f64, key: impl Fn(f64) -> Option<f64>) -> Vec<f32> {
    let rate = f64::from(RATE);
    let frames = (seconds * rate) as usize;
    let mut phase = 0.0;
    let mut level = 0.0;
    let mut hz = 200.0;
    (0..frames)
        .map(|frame| {
            let sung = key(frame as f64 / rate);
            if let Some(key) = sung {
                hz = hz_of(key);
            }
            // 5 ms fades around rests.
            let step = 1.0 / (0.005 * rate);
            level = if sung.is_some() {
                f64::min(level + step, 1.0)
            } else {
                f64::max(level - step, 0.0)
            };
            phase = (phase + hz / rate) % 1.0;
            let sum: f64 = (1..)
                .map(|harmonic| (f64::from(harmonic), f64::from(harmonic) * hz))
                .take_while(|(_, hz)| *hz < 8_000.0)
                .map(|(harmonic, hz)| {
                    let (gain, shift) = tract(hz);
                    gain * (TAU * phase * harmonic + shift).cos()
                })
                .sum();
            (sum * level * 0.1) as f32
        })
        .collect()
}

fn voice(seconds: f64, key: impl Fn(f64) -> Option<f64>) -> AudioDoc {
    AudioDoc {
        sample_rate: RATE,
        planes: vec![sing(seconds, key)],
    }
}

/// Amplitude of `samples` at `hz` through a Hann window.
fn amplitude(samples: &[f32], hz: f64) -> f64 {
    let (mut re, mut im) = (0.0, 0.0);
    for (index, sample) in samples.iter().enumerate() {
        let window = 0.5 - 0.5 * (TAU * index as f64 / samples.len() as f64).cos();
        let angle = TAU * hz * index as f64 / f64::from(RATE);
        re += f64::from(*sample) * window * angle.cos();
        im += f64::from(*sample) * window * angle.sin();
    }
    4.0 * re.hypot(im) / samples.len() as f64
}

/// The pitch near `expected` in MIDI keys whose harmonics are loudest: a
/// measure that shares nothing with the detector.
fn heard(samples: &[f32], expected: f64) -> f64 {
    let power = |key: f64| {
        (1..=6)
            .map(|harmonic| amplitude(samples, hz_of(key) * f64::from(harmonic)).powi(2))
            .sum::<f64>()
    };
    let peak = |middle: f64, step: f64| {
        (-20..=20)
            .map(|index| middle + f64::from(index) * step)
            .map(|key| (key, power(key)))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap()
            .0
    };
    peak(peak(expected, 0.02), 0.001)
}

/// How far the vowel moved, in semitones, and how well it still fits, in
/// dB RMS: the harmonics of `samples` against the tract scaled in
/// frequency.
fn formant_move(samples: &[f32], key: f64) -> (f64, f64) {
    let hz = hz_of(key);
    let harmonics: Vec<(f64, f64)> = (1..)
        .map(|harmonic| f64::from(harmonic) * hz)
        .take_while(|hz| *hz < VOWEL_HZ)
        .map(|hz| (hz, 20.0 * amplitude(samples, hz).max(1e-9).log10()))
        .collect();
    (-90..=90)
        .map(|index| f64::from(index) * 0.1)
        .map(|moved| {
            let scale = 2.0_f64.powf(moved / 12.0);
            let away: Vec<f64> = harmonics
                .iter()
                .map(|(hz, db)| db - 20.0 * tract(hz / scale).0.log10())
                .collect();
            let mean = away.iter().sum::<f64>() / away.len() as f64;
            let square = away.iter().map(|a| (a - mean).powi(2)).sum::<f64>();
            (moved, (square / away.len() as f64).sqrt())
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap()
}

fn seconds(at: f64) -> usize {
    (at * f64::from(RATE)).round() as usize
}

/// Loudest difference between two signals.
fn difference(a: &[f32], b: &[f32]) -> f32 {
    a.iter()
        .zip(b)
        .fold(0.0, |most, (a, b)| most.max((a - b).abs()))
}

#[test]
fn a_vowel_moved_five_semitones_is_in_tune_and_keeps_its_formants() {
    for key in [45.0, 52.3, 57.0, 64.0] {
        let audio = voice(1.6, |_| Some(key));
        let mut doc = detect(&audio);
        assert_eq!(doc.notes.len(), 1, "{:?}", doc.notes);
        assert!((f64::from(doc.notes[0].center) - key).abs() < 0.03);
        let change = NoteChange {
            shift: Some(5.0),
            ..Default::default()
        };
        doc.change(0, change).unwrap();
        let result = render(&audio, &doc);
        assert_eq!(result.frames(), audio.frames());
        let middle = &result.planes[0][seconds(0.3)..seconds(1.3)];
        let cents = (heard(middle, key + 5.0) - key - 5.0) * 100.0;
        assert!(cents.abs() < 5.0, "key {key}: {cents} cents off");
        let (moved, error) = formant_move(middle, key + 5.0);
        eprintln!("key {key}: {cents:.2} cents, formants {moved:.1} semitones, {error:.2} dB");
        assert!(moved.abs() <= 0.6, "key {key}: formants moved {moved}");
        assert!(error < 3.0, "key {key}: vowel off by {error} dB");
    }
}

#[test]
fn formants_move_on_request_and_the_pitch_stays() {
    let audio = voice(1.4, |_| Some(48.0));
    let mut doc = detect(&audio);
    let change = NoteChange {
        formant: Some(4.0),
        ..Default::default()
    };
    doc.change(0, change).unwrap();
    let result = render(&audio, &doc);
    let middle = &result.planes[0][seconds(0.2)..seconds(1.2)];
    assert!((heard(middle, 48.0) - 48.0).abs() < 0.05);
    let (moved, _) = formant_move(middle, 48.0);
    assert!((moved - 4.0).abs() <= 0.7, "formants moved {moved}");
}

/// Two notes, a rest, then a third with vibrato.
fn phrase(at: f64) -> Option<f64> {
    match at {
        ..0.1 => None,
        ..0.6 => Some(57.0),
        ..1.1 => Some(60.2),
        ..1.4 => None,
        ..2.2 => Some(62.0 + 0.8 * (TAU * 5.5 * at).sin()),
        _ => None,
    }
}

#[test]
fn a_phrase_splits_into_its_notes() {
    let doc = detect(&voice(2.4, phrase));
    let found: Vec<(f64, f64, f64)> = doc
        .notes
        .iter()
        .map(|note| {
            let rate = f64::from(RATE);
            (
                note.start as f64 / rate,
                note.end as f64 / rate,
                f64::from(note.center),
            )
        })
        .collect();
    assert_eq!(found.len(), 3, "{found:?}");
    let expected = [(0.1, 0.6, 57.0), (0.6, 1.1, 60.2), (1.4, 2.2, 62.0)];
    for (found, expected) in found.iter().zip(expected) {
        assert!((found.0 - expected.0).abs() < 0.03, "{found:?}");
        assert!((found.1 - expected.1).abs() < 0.03, "{found:?}");
        assert!((found.2 - expected.2).abs() < 0.2, "{found:?}");
    }
    assert_eq!(doc.notes[0].end, doc.notes[1].start);
}

/// The notes of `voice` with the volume of each moment scaled by `level`.
fn notes_at(seconds: f64, level: impl Fn(f64) -> f64, key: impl Fn(f64) -> f64) -> Vec<PitchNote> {
    let mut audio = voice(seconds, |at| Some(key(at)));
    for (frame, sample) in audio.planes[0].iter_mut().enumerate() {
        *sample *= level(frame as f64 / f64::from(RATE)) as f32;
    }
    detect(&audio).notes
}

#[test]
fn a_release_that_falls_away_is_no_note_of_its_own() {
    // The last note fades out over its last stretch and its pitch sags.
    for (release, sag, key) in [(0.1, 1.0, 48.0), (0.1, 1.0, 60.0), (0.2, 3.0, 57.0)] {
        let past = |at: f64| ((at - 0.9) / release).clamp(0.0, 1.0);
        let notes = notes_at(
            0.9 + release,
            |at| 1.0 - past(at),
            |at| {
                if at < 0.4 {
                    key - 3.0
                } else {
                    key + 0.8 * (TAU * 5.0 * at).sin() - sag * past(at)
                }
            },
        );
        assert_eq!(notes.len(), 2, "release {release}, key {key}: {notes:?}");
        assert!((f64::from(notes[1].center) - key).abs() < 0.3, "{notes:?}");
        let end = notes[1].end as f64 / f64::from(RATE);
        assert!(end > 0.9 + release * 0.7, "{notes:?}");
    }
}

#[test]
fn a_short_last_note_sung_at_full_level_stays() {
    let notes = notes_at(1.0, |_| 1.0, |at| if at < 0.88 { 57.0 } else { 55.0 });
    assert_eq!(notes.len(), 2, "{notes:?}");
    assert!((notes[1].center - 55.0).abs() < 0.2, "{notes:?}");
}

#[test]
fn unedited_audio_comes_back_unchanged() {
    let mut audio = voice(2.4, phrase);
    let quiet = audio.planes[0].iter().map(|v| v * 0.5).collect();
    audio.planes.push(quiet);
    let doc = detect(&audio);
    assert!(!doc.is_edited());
    let result = render(&audio, &doc);
    for (a, b) in result.planes.iter().zip(&audio.planes) {
        assert!(difference(a, b) < 1e-4, "{}", difference(a, b));
    }
}

#[test]
fn a_part_renders_as_it_sounds_in_the_whole() {
    let mut audio = voice(2.4, phrase);
    let quiet = audio.planes[0].iter().map(|v| v * 0.5).collect();
    audio.planes.push(quiet);
    let mut doc = detect(&audio);
    let marks = VoiceMarks::find(&audio, &doc);
    let change = NoteChange {
        shift: Some(-3.0),
        formant: Some(2.0),
        ..Default::default()
    };
    doc.change(1, change).unwrap();
    let (start, end) = (doc.notes[2].out_start, doc.notes[2].out_end);
    doc.stretch(2, start, end + 4_000).unwrap();
    assert_eq!(
        marks,
        VoiceMarks::find(&audio, &doc),
        "edits keep the marks"
    );

    let whole = render(&audio, &doc);
    let frames = doc.out_frames();
    let note = doc.notes[1].out_start..doc.notes[1].out_end;
    for part in [note, 0..1, 777..50_000, frames - 5..frames + 5, 9..9] {
        let rendered = render_part(&audio, &doc, &marks, part.clone());
        for (a, b) in rendered.planes.iter().zip(&whole.planes) {
            assert_eq!(a[..], b[part.start..part.end.min(frames)]);
        }
    }
}

/// Time to hear one note of a 3-minute take after an edit.
/// `cargo test -p studio-media --release --lib listen_timing -- --ignored --nocapture`.
#[test]
#[ignore = "timing harness"]
fn listen_timing() {
    const RUNS: usize = 7;
    let audio = voice(180.0, |at| Some(57.0 + (at * 2.0).floor() % 5.0));
    let mut doc = detect(&audio);
    for index in 0..doc.notes.len() {
        let change = NoteChange {
            shift: Some(1.3),
            ..Default::default()
        };
        doc.change(index, change).unwrap();
    }
    let note = &doc.notes[doc.notes.len() / 2];
    let part = note.out_start..note.out_end;
    let median = |work: &dyn Fn()| {
        let mut times: Vec<f64> = (0..RUNS)
            .map(|_| {
                let started = std::time::Instant::now();
                work();
                started.elapsed().as_secs_f64() * 1e3
            })
            .collect();
        times.sort_by(f64::total_cmp);
        times[RUNS / 2]
    };
    let marks = VoiceMarks::find(&audio, &doc);
    let whole = median(&|| {
        std::hint::black_box(render(&audio, &doc));
    });
    let first = median(&|| {
        let marks = VoiceMarks::find(&audio, &doc);
        std::hint::black_box(render_part(&audio, &doc, &marks, part.clone()));
    });
    let again = median(&|| {
        std::hint::black_box(render_part(&audio, &doc, &marks, part.clone()));
    });
    println!("whole {whole:.1} ms | part {first:.1} ms | part with marks kept {again:.1} ms");
}

#[test]
fn moving_one_note_leaves_the_others_alone() {
    let audio = voice(2.4, phrase);
    let mut doc = detect(&audio);
    let change = NoteChange {
        shift: Some(-3.0),
        ..Default::default()
    };
    doc.change(2, change).unwrap();
    assert!(doc.is_edited());
    let result = render(&audio, &doc);
    let before = seconds(1.35);
    assert!(difference(&result.planes[0][..before], &audio.planes[0][..before]) < 1e-4);
    let sung = detect(&result);
    assert!(
        (sung.notes[2].center - 59.0).abs() < 0.2,
        "{:?}",
        sung.notes
    );
}

#[test]
fn correction_pulls_to_the_scale_and_vibrato_can_go() {
    let audio = voice(2.4, phrase);
    let mut doc = detect(&audio);
    let settings = PitchSettings {
        scale: Scale {
            root: 0,
            kind: ScaleKind::Major,
        },
        correction: 1.0,
        transition_ms: 0.0,
    };
    doc.set_settings(settings).unwrap();
    assert_eq!(doc.target(&doc.notes[1]), 60.0);
    let flat = NoteChange {
        drift: Some(0.0),
        vibrato: Some(0.0),
        ..Default::default()
    };
    doc.change(2, flat).unwrap();
    // One note can keep its own amount.
    let own = NoteChange {
        correction: Some(0.0),
        ..Default::default()
    };
    doc.change(1, own).unwrap();
    assert!((doc.target(&doc.notes[1]) - 60.2).abs() < 0.05);
    let sung = detect(&render(&audio, &doc));
    assert_eq!(sung.notes.len(), 3);
    let held = sung.hops(&sung.notes[2]);
    let held = held.start + 10..held.end - 10;
    for pitch in sung.track.pitch[held].iter().flatten() {
        assert!((pitch - 62.0).abs() < 0.12, "{pitch}");
    }
}

#[test]
fn the_transition_glides_between_touching_notes() {
    let audio = voice(1.0, |_| Some(57.0));
    let mut doc = detect(&audio);
    doc.split(0, seconds(0.5)).unwrap();
    let up = NoteChange {
        shift: Some(4.0),
        ..Default::default()
    };
    doc.change(1, up).unwrap();
    let between = |doc: &PitchDoc| {
        let shifts = doc.shifts();
        shifts.iter().filter(|s| **s > 0.2 && **s < 3.8).count()
    };
    let mut settings = PitchSettings {
        transition_ms: 0.0,
        ..Default::default()
    };
    doc.set_settings(settings).unwrap();
    assert_eq!(between(&doc), 0);
    settings.transition_ms = 100.0;
    doc.set_settings(settings).unwrap();
    // 100 ms are 20 hops; the curve's flat ends fall outside the limits.
    assert!((12..=20).contains(&between(&doc)), "{}", between(&doc));
}

#[test]
fn stretching_keeps_the_pitch_and_moves_the_neighbour() {
    let audio = voice(2.4, phrase);
    let mut doc = detect(&audio);
    let start = doc.notes[0].out_start;
    doc.stretch(0, start, seconds(0.85)).unwrap();
    assert_eq!(doc.notes[1].out_start, seconds(0.85));
    let sung = detect(&render(&audio, &doc));
    let rate = f64::from(RATE);
    assert_eq!(sung.notes.len(), 3, "{:?}", sung.notes);
    assert!((sung.notes[0].end as f64 / rate - 0.85).abs() < 0.03);
    assert!((sung.notes[0].center - 57.0).abs() < 0.05);
    assert!((sung.notes[1].center - 60.2).abs() < 0.05);
    assert!((sung.notes[2].start as f64 / rate - 1.4).abs() < 0.03);

    // Past the neighbour's shortest length, or over the next note.
    let kept = doc.clone();
    assert!(doc.stretch(0, start, seconds(1.09)).is_err());
    assert!(doc.stretch(2, seconds(1.0), seconds(2.2)).is_err());
    assert_eq!(doc, kept);

    // The last note may run past the source.
    let last = doc.notes[2].out_start;
    doc.stretch(2, last, seconds(3.0)).unwrap();
    assert_eq!(render(&audio, &doc).frames(), seconds(3.0));
    doc.reset(2).unwrap();
    assert_eq!(doc.out_frames(), audio.frames());
}

#[test]
fn split_and_join_measure_the_pitch_again() {
    let audio = voice(2.4, phrase);
    let mut doc = detect(&audio);
    doc.join(0).unwrap();
    assert_eq!(doc.notes.len(), 2);
    doc.split(0, seconds(0.6)).unwrap();
    assert!((doc.notes[0].center - 57.0).abs() < 0.05);
    assert!((doc.notes[1].center - 60.2).abs() < 0.05);
    assert!(matches!(doc.join(2), Err(PitchError::NothingToJoin(2))));
    assert!(matches!(doc.join(3), Err(PitchError::NoNote(3, 3))));
    let edge = doc.notes[0].out_start + 1;
    assert!(matches!(doc.split(0, edge), Err(PitchError::Split)));
}

#[test]
fn settings_out_of_range_change_nothing() {
    let mut doc = detect(&voice(0.5, |_| Some(57.0)));
    let kept = doc.clone();
    for change in [
        NoteChange {
            shift: Some(f32::NAN),
            ..Default::default()
        },
        NoteChange {
            formant: Some(13.0),
            ..Default::default()
        },
        NoteChange {
            gain_db: Some(6.0),
            vibrato: Some(-0.1),
            ..Default::default()
        },
    ] {
        assert!(matches!(
            doc.change(0, change),
            Err(PitchError::Range { .. })
        ));
    }
    assert_eq!(doc, kept);
}

#[test]
fn gain_changes_only_its_note() {
    let audio = voice(2.4, phrase);
    let mut doc = detect(&audio);
    let quieter = NoteChange {
        gain_db: Some(-6.0),
        ..Default::default()
    };
    doc.change(1, quieter).unwrap();
    let result = render(&audio, &doc);
    let level = |audio: &AudioDoc, from: f64, to: f64| {
        let part = &audio.planes[0][seconds(from)..seconds(to)];
        (part.iter().map(|v| v * v).sum::<f32>() / part.len() as f32).sqrt()
    };
    let changed = level(&result, 0.7, 1.0) / level(&audio, 0.7, 1.0);
    assert!((changed - 0.501).abs() < 0.01, "{changed}");
    let kept = level(&result, 0.2, 0.5) / level(&audio, 0.2, 0.5);
    assert!((kept - 1.0).abs() < 1e-3, "{kept}");
    let notes = doc.sung_notes();
    assert_eq!(
        notes.iter().map(|n| n.key).collect::<Vec<_>>(),
        [57, 60, 62]
    );
    assert!(notes[1].velocity < notes[0].velocity);
}

#[test]
fn silence_and_noise_have_no_notes() {
    let silent = AudioDoc::silent(RATE, 1, 20_000);
    assert!(detect(&silent).notes.is_empty());
    assert_eq!(render(&silent, &detect(&silent)), silent);
    let empty = AudioDoc::silent(RATE, 2, 0);
    assert_eq!(render(&empty, &detect(&empty)), empty);
    let mut state = 1_u32;
    let noise = (0..40_000)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 16) as f32 / 65_536.0 - 0.5
        })
        .collect();
    let noise = AudioDoc {
        sample_rate: RATE,
        planes: vec![noise],
    };
    let doc = detect(&noise);
    assert!(doc.notes.is_empty(), "{:?}", doc.notes);
    assert!(difference(&render(&noise, &doc).planes[0], &noise.planes[0]) < 1e-4);
}

#[test]
fn a_render_never_replaces_a_file() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("Vox.wav");
    save_wav(&voice(0.4, |_| Some(57.0)), &source).unwrap();
    let before = std::fs::read(&source).unwrap();
    let (audio, doc) = open_voice(&source).unwrap();
    let output = free_output(dir.path(), &source).unwrap();
    assert_eq!(output, dir.path().join("Vox tuned.wav"));
    let report = save_render(&audio, &doc, &source, &output).unwrap();
    assert_eq!(report.frames, audio.frames());
    assert_eq!(load_audio(&output).unwrap().frames(), audio.frames());
    assert_eq!(
        free_output(dir.path(), &output).unwrap(),
        dir.path().join("Vox tuned 2.wav")
    );
    for taken in [&source, &output] {
        assert!(matches!(
            save_render(&audio, &doc, &source, taken),
            Err(PitchError::Audio(
                AudioEditError::OverwriteSource(_) | AudioEditError::OutputExists(_)
            ))
        ));
    }
    assert_eq!(std::fs::read(&source).unwrap(), before);
}

#[test]
fn saved_notes_come_back_and_bad_ones_are_refused() {
    let audio = voice(2.4, phrase);
    let clean = detect(&audio);
    let mut doc = clean.clone();
    doc.set_settings(PitchSettings {
        correction: 0.5,
        ..doc.settings
    })
    .unwrap();
    doc.split(0, doc.notes[0].out_end / 2).unwrap();
    let change = NoteChange {
        shift: Some(2.0),
        vibrato: Some(0.0),
        ..Default::default()
    };
    doc.change(1, change).unwrap();
    let sheet = doc.sheet();
    let mut opened = clean.clone();
    opened.restore(&sheet).unwrap();
    assert_eq!(opened, doc);

    let spoil: [fn(&mut studio_core::PitchSheet); 6] = [
        |sheet| sheet.frames += 1,
        |sheet| sheet.settings.scale.root = 12,
        |sheet| sheet.notes[1].start = 0,
        |sheet| sheet.notes[0].shift = f32::NAN,
        |sheet| sheet.notes.last_mut().unwrap().end = usize::MAX,
        |sheet| sheet.notes.last_mut().unwrap().out_end = usize::MAX,
    ];
    for spoil in spoil {
        let mut bad = sheet.clone();
        spoil(&mut bad);
        assert!(opened.restore(&bad).is_err());
        assert_eq!(opened, doc);
    }
}
