use super::*;
use crate::ids::{ChannelId, ClipId, PlaylistTrackId};
use crate::project::{Clip, ClipSource};
use crate::time::{Bpm, Tick};

const CURVES: [FadeCurve; 5] = [
    FadeCurve::Linear,
    FadeCurve::EqualPower,
    FadeCurve::Exponential,
    FadeCurve::Logarithmic,
    FadeCurve::SCurve,
];

fn audio_clip(id: u64, start: u64, length: u64, audio: AudioClipParams) -> Clip {
    Clip {
        id: ClipId(id),
        track: PlaylistTrackId(1),
        start: Tick(start),
        length: Tick(length),
        source: ClipSource::Audio {
            channel: ChannelId(1),
            offset_frames: 0,
            audio,
        },
        muted: false,
    }
}

#[test]
fn every_curve_runs_from_silence_to_full_and_never_falls() {
    for curve in CURVES {
        assert_eq!(fade_gain(curve, 0.0), 0.0, "{curve:?}");
        assert!((fade_gain(curve, 1.0) - 1.0).abs() < 1e-6, "{curve:?}");
        let mut last = 0.0;
        for step in 0..=100 {
            let gain = fade_gain(curve, step as f32 / 100.0);
            assert!(gain >= last - 1e-6, "{curve:?} falls at {step}");
            last = gain;
        }
        assert_eq!(fade_gain(curve, -1.0), 0.0);
        assert!((fade_gain(curve, 2.0) - 1.0).abs() < 1e-6);
    }
}

#[test]
fn curves_have_their_shape_at_the_midpoint() {
    assert!((fade_gain(FadeCurve::Linear, 0.5) - 0.5).abs() < 1e-6);
    assert!((fade_gain(FadeCurve::EqualPower, 0.5) - 0.5_f32.sqrt()).abs() < 1e-6);
    assert!((fade_gain(FadeCurve::Exponential, 0.5) - 0.25).abs() < 1e-6);
    assert!((fade_gain(FadeCurve::Logarithmic, 0.5) - 0.75).abs() < 1e-6);
    assert!((fade_gain(FadeCurve::SCurve, 0.5) - 0.5).abs() < 1e-6);
}

#[test]
fn fades_gain_combines_both_ends() {
    let fades = ClipFades {
        fade_in: Tick(10),
        fade_out: Tick(20),
        ..ClipFades::default()
    };
    assert_eq!(fades_gain(fades, 0.0, 100.0), 0.0);
    assert!((fades_gain(fades, 5.0, 100.0) - 0.5).abs() < 1e-6);
    assert_eq!(fades_gain(fades, 50.0, 100.0), 1.0);
    assert!((fades_gain(fades, 90.0, 100.0) - 0.5).abs() < 1e-6);
    assert_eq!(fades_gain(fades, 100.0, 100.0), 0.0);
}

#[test]
fn overlapping_clips_crossfade_with_constant_power() {
    let first = audio_clip(1, 0, 100, AudioClipParams::default());
    let second = audio_clip(2, 60, 100, AudioClipParams::default());
    let clips = [first, second];
    let a = clip_fades(&first, &clips).unwrap();
    let b = clip_fades(&second, &clips).unwrap();
    assert_eq!(a.fade_out, Tick(40));
    assert_eq!(a.fade_out_curve, FadeCurve::EqualPower);
    assert_eq!(a.fade_in, Tick::ZERO);
    assert_eq!(b.fade_in, Tick(40));
    assert_eq!(b.fade_in_curve, FadeCurve::EqualPower);
    assert_eq!(b.fade_out, Tick::ZERO);
    for song_tick in [60.0, 70.0, 80.0, 95.0, 100.0] {
        let ga = fades_gain(a, song_tick, 100.0);
        let gb = fades_gain(b, song_tick - 60.0, 100.0);
        let power = ga * ga + gb * gb;
        assert!((power - 1.0).abs() < 1e-5, "power {power} at {song_tick}");
    }
}

#[test]
fn crossfades_skip_other_tracks_muted_clips_and_contained_clips() {
    let user = AudioClipParams {
        fade_out: Tick(50),
        fade_out_curve: FadeCurve::SCurve,
        ..AudioClipParams::default()
    };
    let first = audio_clip(1, 0, 100, user);
    let mut other_track = audio_clip(2, 60, 100, AudioClipParams::default());
    other_track.track = PlaylistTrackId(2);
    let mut muted = audio_clip(3, 60, 100, AudioClipParams::default());
    muted.muted = true;
    let inside = audio_clip(4, 10, 20, AudioClipParams::default());
    let short_overlap = audio_clip(5, 80, 100, AudioClipParams::default());
    let clips = [first, other_track, muted, inside, short_overlap];
    let fades = clip_fades(&first, &clips).unwrap();
    // The user's longer fade wins over the 20 tick overlap and keeps its curve.
    assert_eq!(fades.fade_out, Tick(50));
    assert_eq!(fades.fade_out_curve, FadeCurve::SCurve);
    assert_eq!(fades.fade_in, Tick::ZERO);
    assert_eq!(clip_fades(&inside, &clips).unwrap().fade_in, Tick::ZERO);
}

#[test]
fn fades_never_exceed_the_clip() {
    let clip = audio_clip(
        1,
        0,
        30,
        AudioClipParams {
            fade_in: Tick(100),
            fade_out: Tick(100),
            ..AudioClipParams::default()
        },
    );
    let fades = clip_fades(&clip, &[clip]).unwrap();
    assert_eq!((fades.fade_in, fades.fade_out), (Tick(30), Tick(30)));
}

#[test]
fn stretch_and_pitch_factors() {
    let tempo = Bpm(140.0);
    let plain = AudioClipParams::default();
    assert_eq!(plain.time_ratio(tempo), 1.0);
    assert!(plain.is_unprocessed(tempo));
    let up = AudioClipParams {
        pitch_cents: 1200,
        ..plain
    };
    assert!((up.pitch_factor() - 2.0).abs() < 1e-12);
    assert!((up.buffer_ratio(tempo) - 2.0).abs() < 1e-12);
    let fifth_down = AudioClipParams {
        pitch_cents: -700,
        ..plain
    };
    assert!((fifth_down.pitch_factor() - 2.0_f64.powf(-7.0 / 12.0)).abs() < 1e-12);
    let fit = AudioClipParams {
        stretch: ClipStretch::from_source_tempo(Bpm(120.0)),
        ..plain
    };
    assert!((fit.time_ratio(tempo) - 120.0 / 140.0).abs() < 1e-9);
    let double = AudioClipParams {
        stretch: ClipStretch::from_ratio(2.0),
        pitch_cents: 1200,
        ..plain
    };
    assert!((double.buffer_ratio(tempo) - 4.0).abs() < 1e-9);
    assert_eq!(ClipStretch::from_ratio(1.0), ClipStretch::Off);
    assert_eq!(
        ClipStretch::from_ratio(10.0),
        ClipStretch::Ratio { ppm: 4_000_000 }
    );
    let over = AudioClipParams {
        pitch_cents: 5000,
        ..plain
    };
    assert!((over.pitch_factor() - 2.0).abs() < 1e-12);
}

#[test]
fn varispeed_ties_the_length_to_the_pitch() {
    let tempo = Bpm(140.0);
    let tape = AudioClipParams {
        pitch_cents: 1200,
        varispeed: true,
        ..AudioClipParams::default()
    };
    // An octave up plays twice as fast: half the length, no stretching.
    assert!((tape.time_ratio(tempo) - 0.5).abs() < 1e-12);
    assert!((tape.buffer_ratio(tempo) - 1.0).abs() < 1e-12);
    assert!(tape.is_unprocessed(tempo));
    let stretched = AudioClipParams {
        stretch: ClipStretch::from_ratio(2.0),
        ..tape
    };
    assert!((stretched.stretch_ratio(tempo) - 2.0).abs() < 1e-12);
    assert!((stretched.time_ratio(tempo) - 1.0).abs() < 1e-12);
    assert!((stretched.buffer_ratio(tempo) - 2.0).abs() < 1e-12);
    let reversed = AudioClipParams {
        reverse: true,
        ..AudioClipParams::default()
    };
    assert!(!reversed.is_unprocessed(tempo));
}

#[test]
fn old_clip_json_without_settings_loads_with_defaults() {
    let json = r#"{"Audio":{"channel":1,"offset_frames":5}}"#;
    let source: ClipSource = serde_json::from_str(json).unwrap();
    assert_eq!(
        source,
        ClipSource::Audio {
            channel: ChannelId(1),
            offset_frames: 5,
            audio: AudioClipParams::default(),
        }
    );
    assert_eq!(serde_json::to_string(&source).unwrap(), json);
    let set = ClipSource::Audio {
        channel: ChannelId(1),
        offset_frames: 5,
        audio: AudioClipParams {
            fade_in: Tick(48),
            stretch: ClipStretch::Ratio { ppm: 1_500_000 },
            reverse: true,
            varispeed: true,
            source_bpm_milli: 174_000,
            ..AudioClipParams::default()
        },
    };
    let text = serde_json::to_string(&set).unwrap();
    assert_eq!(serde_json::from_str::<ClipSource>(&text).unwrap(), set);
}

#[test]
fn neighbor_index_matches_comparing_every_pair() {
    let user = AudioClipParams {
        fade_in: Tick(7),
        fade_out: Tick(30),
        fade_out_curve: FadeCurve::SCurve,
        ..AudioClipParams::default()
    };
    // A fixed pseudo-random mix of tracks, starts, lengths, mutes and
    // pattern clips, with long clips spanning many short ones.
    let mut seed = 0x9e37_79b9_u64;
    let mut next = |range: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % range
    };
    let clips: Vec<Clip> = (1..=600)
        .map(|id| {
            let length = if next(20) == 0 { 2_000 } else { 1 + next(200) };
            let mut clip = audio_clip(id, next(5_000), length, user);
            clip.track = PlaylistTrackId(1 + next(4) as u32);
            clip.muted = next(9) == 0;
            if next(11) == 0 {
                clip.source = ClipSource::Pattern {
                    pattern: crate::ids::PatternId(1),
                    offset: Tick::ZERO,
                };
            }
            clip
        })
        .collect();
    let neighbors = ClipNeighbors::new(&clips);
    let mut crossfaded = 0;
    for clip in &clips {
        let fades = clip_fades(clip, &clips);
        assert_eq!(neighbors.fades(clip), fades, "{clip:?}");
        crossfaded += usize::from(fades.is_some_and(|fades| {
            fades.fade_in_curve == FadeCurve::EqualPower
                || fades.fade_out_curve == FadeCurve::EqualPower
        }));
    }
    assert!(crossfaded > 100, "only {crossfaded} clips crossfade");
}

#[test]
fn clip_gain_follows_decibels_and_stays_in_range() {
    let unity = AudioClipParams::default();
    assert_eq!(unity.gain(), 1.0);
    let half = AudioClipParams {
        gain_millibels: -602,
        ..unity
    };
    assert!((half.gain() - 0.5).abs() < 1e-3, "{}", half.gain());
    let loud = AudioClipParams {
        gain_millibels: 600,
        ..unity
    };
    assert!((loud.gain() - 1.995).abs() < 1e-3, "{}", loud.gain());
    assert_eq!(clip_gain(i16::MAX), clip_gain(CLIP_GAIN_MILLIBELS_MAX));
    assert_eq!(clip_gain(i16::MIN), clip_gain(CLIP_GAIN_MILLIBELS_MIN));
    assert!(
        half.is_unprocessed(Bpm(120.0)),
        "gain needs no prepared audio"
    );
}

#[test]
fn a_resampled_stretch_changes_the_speed_instead_of_the_buffer() {
    let tempo = Bpm(120.0);
    let tape = AudioClipParams {
        stretch: ClipStretch::from_ratio(2.0),
        stretch_mode: StretchMode::Resample,
        ..AudioClipParams::default()
    };
    // Twice as long by playing at half speed: an octave down, nothing to
    // stretch.
    assert!((tape.time_ratio(tempo) - 2.0).abs() < 1e-12);
    assert!((tape.speed(tempo) - 0.5).abs() < 1e-12);
    assert!((tape.buffer_ratio(tempo) - 1.0).abs() < 1e-12);
    assert!(tape.is_unprocessed(tempo));
    // A pitch shift on top still keeps the length.
    let shifted = AudioClipParams {
        pitch_cents: 1200,
        ..tape
    };
    assert!((shifted.time_ratio(tempo) - 2.0).abs() < 1e-12);
    assert!((shifted.speed(tempo) - 1.0).abs() < 1e-12);
    assert!((shifted.buffer_ratio(tempo) - 2.0).abs() < 1e-12);
    // Keeping the pitch plays the stretched buffer at the pitch speed.
    let kept = AudioClipParams {
        stretch_mode: StretchMode::KeepPitch,
        ..shifted
    };
    assert!((kept.speed(tempo) - 2.0).abs() < 1e-12);
    assert!((kept.buffer_ratio(tempo) - 4.0).abs() < 1e-12);
}

#[test]
fn clip_settings_saved_before_gain_and_stretch_mode_load_with_defaults() {
    let json = r#"{"fade_in":96,"fade_in_curve":"s_curve","pitch_cents":300,"reverse":true}"#;
    let audio: AudioClipParams = serde_json::from_str(json).unwrap();
    assert_eq!(audio.gain_millibels, 0);
    assert_eq!(audio.stretch_mode, StretchMode::KeepPitch);
    assert_eq!(audio.pitch_cents, 300);
    assert!(audio.reverse);
    // Defaults stay out of the file, so older builds read new files.
    assert_eq!(serde_json::to_string(&audio).unwrap(), json);
    let new = AudioClipParams {
        gain_millibels: -350,
        stretch_mode: StretchMode::Resample,
        ..audio
    };
    let saved = serde_json::to_string(&new).unwrap();
    assert!(saved.contains(r#""gain_millibels":-350"#), "{saved}");
    assert!(saved.contains(r#""stretch_mode":"resample""#), "{saved}");
    assert_eq!(
        serde_json::from_str::<AudioClipParams>(&saved).unwrap(),
        new
    );
}

#[test]
fn every_curve_has_its_gain_at_known_fade_positions() {
    let fades = |curve| ClipFades {
        fade_in: Tick(100),
        fade_out: Tick(100),
        fade_in_curve: curve,
        fade_out_curve: curve,
    };
    // Quarter of the way into a fade in, and the same distance before the
    // end of a 400 tick clip.
    let expected = [
        (FadeCurve::Linear, 0.25),
        (
            FadeCurve::EqualPower,
            (0.25 * std::f32::consts::FRAC_PI_2).sin(),
        ),
        (FadeCurve::Exponential, 0.0625),
        (FadeCurve::Logarithmic, 0.4375),
        (FadeCurve::SCurve, 0.15625),
    ];
    for (curve, gain) in expected {
        let at_in = fades_gain(fades(curve), 25.0, 400.0);
        let at_out = fades_gain(fades(curve), 375.0, 400.0);
        assert!((at_in - gain).abs() < 1e-6, "{curve:?} in: {at_in}");
        assert!((at_out - gain).abs() < 1e-6, "{curve:?} out: {at_out}");
        assert_eq!(fades_gain(fades(curve), 200.0, 400.0), 1.0);
    }
}

#[test]
fn fades_are_exact_at_both_ends_for_every_curve() {
    for curve in CURVES {
        let fades = ClipFades {
            fade_in: Tick(48),
            fade_out: Tick(96),
            fade_in_curve: curve,
            fade_out_curve: curve,
        };
        assert_eq!(fades_gain(fades, 0.0, 384.0), 0.0, "{curve:?} start");
        assert_eq!(fades_gain(fades, 48.0, 384.0), 1.0, "{curve:?} full");
        assert_eq!(fades_gain(fades, 288.0, 384.0), 1.0, "{curve:?} hold");
        assert_eq!(fades_gain(fades, 384.0, 384.0), 0.0, "{curve:?} end");
        assert_eq!(fade_gain(curve, 1.0), 1.0, "{curve:?}");
    }
}

#[test]
fn following_the_tempo_remembers_the_source_tempo() {
    let mut audio = AudioClipParams::default();
    assert!(!audio.set_follow_tempo(true), "no tempo known");
    assert!(audio.is_default());
    audio.set_source_bpm(Bpm(174.0));
    assert!(!audio.follows_tempo());
    assert_eq!(audio.time_ratio(Bpm(87.0)), 1.0);
    assert!(audio.set_follow_tempo(true));
    assert_eq!(audio.time_ratio(Bpm(87.0)), 2.0);
    // Correcting the tempo of a following clip restretches it.
    audio.set_source_bpm(Bpm(87.0));
    assert_eq!(audio.time_ratio(Bpm(87.0)), 1.0);
    assert!(audio.set_follow_tempo(false));
    assert_eq!(audio.stretch, ClipStretch::Off);
    assert_eq!(audio.source_bpm(), Some(Bpm(87.0)));
    // A clip saved before the source tempo had its own field keeps it too.
    let mut old = AudioClipParams {
        stretch: ClipStretch::from_source_tempo(Bpm(100.0)),
        ..AudioClipParams::default()
    };
    old.set_stretch(ClipStretch::from_ratio(2.0));
    assert_eq!(old.source_bpm(), Some(Bpm(100.0)));
}
