use std::time::Instant;

use realfft::RealFftPlanner;

use super::{BELLWOOD_ID, Bellwood};
use crate::builtin::instrument::hz;
use crate::builtin::probe::*;
use crate::layout::ValueOf;
use crate::{
    Event, EventKind, NoteEvent, ParamId, ProcessBlock, ProcessSetup, Processor, ProcessorInstance,
    TransportInfo,
};

/// FFT length for the pitch checks.
const FFT: usize = 32_768;

/// A Bellwood with the extras off: no mallet noise, tube, motor or spread,
/// an open tone and a quiet level so the output's soft limit stays linear.
fn plain() -> ProcessorInstance {
    let mut bellwood = instance(BELLWOOD_ID);
    for (name, value) in [
        ("Mallet Noise", 0.0),
        ("Resonator", 0.0),
        ("Motor", 0.0),
        ("Spread", 0.0),
        ("Tone", 20_000.0),
        ("Level", 0.2),
    ] {
        set(&mut bellwood, name, value);
    }
    bellwood
}

fn play(bellwood: &mut ProcessorInstance, seconds: f64, events: &[Event]) -> [Vec<f32>; 2] {
    let audio = render(bellwood, frames(seconds), events, TransportInfo::default());
    assert_clean(&audio);
    audio
}

fn left(bellwood: &mut ProcessorInstance, seconds: f64, events: &[Event]) -> Vec<f32> {
    let [left, _] = play(bellwood, seconds, events);
    left
}

fn window(samples: &[f32], from: f64, to: f64) -> &[f32] {
    &samples[frames(from)..frames(to)]
}

fn struck(key: u8, velocity: f32, frame: usize) -> Event {
    Event {
        offset: frame as u32,
        kind: EventKind::NoteOn(NoteEvent {
            velocity,
            ..note(key)
        }),
    }
}

/// Energy of the first difference over energy: higher for brighter sound.
fn brightness(samples: &[f32]) -> f64 {
    let energy: f64 = samples.iter().map(|&x| f64::from(x).powi(2)).sum();
    let slope: f64 = samples
        .windows(2)
        .map(|pair| f64::from(pair[1] - pair[0]).powi(2))
        .sum();
    slope / energy.max(1e-12)
}

/// The strongest frequency between `low` and `high` Hz in a Hann-windowed
/// spectrum of `samples` at `rate`, refined by parabolic interpolation on
/// the log magnitudes.
fn strongest_hz(samples: &[f32], rate: f64, low: f64, high: f64) -> f64 {
    let length = samples.len();
    let fft = RealFftPlanner::<f64>::new().plan_fft_forward(length);
    let mut input: Vec<f64> = samples
        .iter()
        .enumerate()
        .map(|(index, &sample)| {
            let x = std::f64::consts::TAU * index as f64 / length as f64;
            f64::from(sample) * (0.5 - 0.5 * x.cos())
        })
        .collect();
    let mut output = fft.make_output_vec();
    fft.process(&mut input, &mut output).expect("fft");
    let bin = |hz: f64| (hz * length as f64 / rate) as usize;
    let magnitude = |index: usize| output[index].norm().max(1e-30).ln();
    let best = (bin(low).max(1)..bin(high).min(output.len() - 2))
        .max_by(|&a, &b| magnitude(a).total_cmp(&magnitude(b)))
        .expect("bins");
    let (a, b, c) = (magnitude(best - 1), magnitude(best), magnitude(best + 1));
    let shift = 0.5 * (a - c) / (a - 2.0 * b + c);
    (best as f64 + shift) * rate / length as f64
}

/// Renders a bare Bellwood at `rate`, with every frame's events from
/// `events` at absolute frames.
fn render_at(rate: u32, params: &[(usize, f64)], frames: usize, events: &[Event]) -> Vec<f32> {
    let mut bellwood = Bellwood::new();
    bellwood.prepare(&ProcessSetup {
        sample_rate: rate,
        max_block_frames: BLOCK,
    });
    for &(id, value) in params {
        bellwood.set_param(ParamId(id as u32), value);
    }
    let mut left = vec![0.0; frames];
    let mut right = vec![0.0; frames];
    let silence = [0.0; BLOCK];
    let mut local = Vec::new();
    for start in (0..frames).step_by(BLOCK) {
        let end = (start + BLOCK).min(frames);
        local.clear();
        local.extend(events.iter().filter_map(|event| {
            let offset = event.offset as usize;
            (start..end).contains(&offset).then(|| Event {
                offset: (offset - start) as u32,
                kind: event.kind,
            })
        }));
        let mut block = ProcessBlock {
            frames: end - start,
            inputs: [&silence[..end - start]; 2],
            outputs: [&mut left[start..end], &mut right[start..end]],
            sidechain: None,
            events: &local,
            transport: TransportInfo::default(),
        };
        bellwood.process(&mut block);
    }
    assert!(left.iter().chain(&right).all(|sample| sample.is_finite()));
    left
}

#[test]
fn notes_sound_at_their_pitch_at_every_rate() {
    use super::params::*;
    let quiet = [
        (MALLET_NOISE, 0.0),
        (RESONATOR, 0.0),
        (SPREAD, 0.0),
        (TONE, 20_000.0),
        (LEVEL, 0.2),
        (DECAY, 20_000.0),
    ];
    for rate in [44_100, 48_000, 96_000] {
        for key in [45_u8, 69, 93] {
            let expected = hz(f64::from(key));
            let start = rate as usize / 10;
            let audio = render_at(rate, &quiet, start + FFT, &[on(key, 0)]);
            let found = strongest_hz(
                &audio[start..],
                f64::from(rate),
                expected * 0.8,
                expected * 1.2,
            );
            assert_pitch(found, expected, 2.0);
        }
    }
}

#[test]
fn every_model_sounds_and_the_bars_sit_at_pitch() {
    for model in 0..6 {
        let mut bellwood = plain();
        set(&mut bellwood, "Model", f64::from(model));
        let audio = left(&mut bellwood, 0.6, &[on(69, 0)]);
        assert!(peak(&audio) > 0.02, "model {model}: peak {}", peak(&audio));
        if model != 3 {
            assert_pitch(pitch(window(&audio, 0.2, 0.5), 440.0), 440.0, 5.0);
        }
    }
}

#[test]
fn a_harder_mallet_is_brighter() {
    let tone = |hardness: f64| {
        let mut bellwood = plain();
        set(&mut bellwood, "Hardness", hardness);
        set(&mut bellwood, "Velocity Hardness", 0.0);
        brightness(window(&left(&mut bellwood, 0.2, &[on(57, 0)]), 0.0, 0.1))
    };
    assert!(tone(1.0) > tone(0.0) * 2.0, "{} {}", tone(1.0), tone(0.0));
}

#[test]
fn velocity_sets_the_level_and_the_brightness() {
    let strike = |velocity: f32| {
        let mut bellwood = plain();
        set(&mut bellwood, "Velocity", 1.0);
        set(&mut bellwood, "Velocity Hardness", 1.0);
        let audio = left(&mut bellwood, 0.2, &[struck(57, velocity, 0)]);
        (peak(&audio), brightness(window(&audio, 0.0, 0.1)))
    };
    let (soft_level, soft_tone) = strike(0.2);
    let (hard_level, hard_tone) = strike(1.0);
    assert!(hard_level > soft_level * 3.0, "{hard_level} {soft_level}");
    assert!(hard_tone > soft_tone * 1.3, "{hard_tone} {soft_tone}");
}

#[test]
fn the_release_tail_ends_in_silence() {
    let mut bellwood = plain();
    set(&mut bellwood, "Release", 50.0);
    set(&mut bellwood, "Decay", 20_000.0);
    let audio = left(&mut bellwood, 1.5, &[on(60, 0), off(60, frames(0.3))]);
    assert!(peak(window(&audio, 0.1, 0.3)) > 0.05);
    assert!(peak(window(&audio, 0.45, 0.5)) < 1e-3);
    assert_eq!(peak(window(&audio, 1.0, 1.5)), 0.0);
}

#[test]
fn sustain_holds_the_ring_until_it_is_lifted() {
    let mut bellwood = plain();
    set(&mut bellwood, "Release", 50.0);
    set(&mut bellwood, "Decay", 20_000.0);
    set(&mut bellwood, "Sustain", 1.0);
    let lift = Event {
        offset: frames(0.8) as u32,
        kind: EventKind::Param {
            id: param(&bellwood, "Sustain"),
            value: 0.0,
        },
    };
    let audio = left(&mut bellwood, 1.5, &[on(60, 0), off(60, frames(0.2)), lift]);
    assert!(peak(window(&audio, 0.6, 0.8)) > 0.02, "held");
    assert_eq!(peak(window(&audio, 1.2, 1.5)), 0.0, "lifted");
}

#[test]
fn striking_a_ringing_bar_again_adds_to_it() {
    let mut bellwood = plain();
    let audio = left(&mut bellwood, 0.6, &[on(60, 0), on(60, frames(0.3))]);
    let before = peak(window(&audio, 0.25, 0.3));
    let jump = audio[frames(0.3) - 1..frames(0.3) + 2]
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .fold(0.0, f32::max);
    // No reset to zero: the sample after the strike stays near the ring.
    assert!(jump < before, "jump {jump} against ring {before}");
}

#[test]
fn pitch_bend_and_fine_move_the_note() {
    let mut bellwood = plain();
    set(&mut bellwood, "Fine", 0.5);
    let bend = Event {
        offset: 0,
        kind: EventKind::PitchBend {
            channel: 0,
            value: 1.0,
        },
    };
    let audio = left(&mut bellwood, 0.6, &[bend, on(57, 0)]);
    let expected = hz(57.5 + crate::config::PITCH_BEND_RANGE_SEMITONES);
    assert_pitch(pitch(window(&audio, 0.2, 0.55), expected), expected, 5.0);
}

#[test]
fn spread_pans_low_keys_left_and_high_keys_right() {
    let sides = |key: u8| {
        let mut bellwood = plain();
        set(&mut bellwood, "Spread", 1.0);
        let [left, right] = play(&mut bellwood, 0.3, &[on(key, 0)]);
        (peak(&left), peak(&right))
    };
    let (left, right) = sides(30);
    assert!(left > right * 2.0, "low key {left} {right}");
    let (left, right) = sides(90);
    assert!(right > left * 2.0, "high key {left} {right}");
}

#[test]
fn sixty_four_notes_steal_voices_and_stay_bounded() {
    let mut bellwood = instance(BELLWOOD_ID);
    set(&mut bellwood, "Sustain", 1.0);
    let key = |n: usize| 30 + (n % 64) as u8;
    let mut events: Vec<Event> = (0..64).map(|n| struck(key(n), 1.0, 0)).collect();
    events.extend((0..64).map(|n| struck(key(n * 7), 1.0, frames(0.5) + n * 300)));
    let [left, right] = play(&mut bellwood, 1.5, &events);
    let loudest = peak(&left).max(peak(&right));
    assert!((0.05..1.0).contains(&loudest), "peak {loudest}");
}

#[test]
fn silence_stays_silent_and_extremes_stay_finite() {
    let mut bellwood = instance(BELLWOOD_ID);
    assert_eq!(peak(&left(&mut bellwood, 0.3, &[])), 0.0);
    for high in [false, true] {
        let mut bellwood = instance(BELLWOOD_ID);
        set_all(&mut bellwood, high);
        set(&mut bellwood, "Release", 10.0);
        set(&mut bellwood, "Sustain", 0.0);
        let mut events: Vec<Event> = (0..=127).step_by(7).map(|key| on(key, 0)).collect();
        events.push(Event {
            offset: frames(0.3) as u32,
            kind: EventKind::AllNotesOff,
        });
        let audio = left(&mut bellwood, 2.0, &events);
        assert_eq!(peak(&audio[frames(1.8)..]), 0.0, "high {high}");
    }
}

fn default_value(id: ParamId) -> f64 {
    super::params::SPECS[id.0 as usize].3
}

#[test]
fn the_editor_pictures_stay_in_bounds_and_follow_the_settings() {
    for model in 0..6 {
        let value = move |id: ParamId| {
            if id.0 as usize == super::params::MODEL {
                f64::from(model)
            } else {
                default_value(id)
            }
        };
        let value: ValueOf<'_> = &value;
        for draw in [super::layout::modes_picture, super::layout::ring_picture] {
            let points = draw(value);
            assert!(points.len() > 2);
            assert!(
                points
                    .iter()
                    .all(|[x, y]| (0.0..=1.0).contains(x) && (0.0..=1.0).contains(y))
            );
        }
    }
    let ring = |decay: f64| {
        let value = move |id: ParamId| {
            if id.0 as usize == super::params::DECAY {
                decay
            } else {
                default_value(id)
            }
        };
        super::layout::ring_picture(&value)[super::config::CURVE_POINTS / 4][1]
    };
    assert!(ring(10_000.0) > ring(500.0));
}

#[test]
fn every_factory_preset_plays_a_clean_note_and_survives_saving() {
    let registry = crate::Registry::with_builtins();
    let presets = crate::factory_presets(&registry).expect("presets build");
    let setup = ProcessSetup {
        sample_rate: RATE,
        max_block_frames: BLOCK,
    };
    let mut count = 0;
    for (entry, preset) in presets
        .iter()
        .filter(|(entry, _)| entry.processor == BELLWOOD_ID)
    {
        let text = preset.to_json().expect("serializes");
        assert_eq!(&crate::Preset::from_json(&text).expect("parses"), preset);
        let mut bellwood = registry
            .instantiate(&preset.config, &setup)
            .expect("preset instantiates");
        let events = [on(60, 0), on(64, 0), on(67, 0), off(60, frames(0.5))];
        let audio = left(&mut bellwood, 0.8, &events);
        let loudest = peak(&audio);
        assert!(
            (0.05..0.95).contains(&loudest),
            "{}: peak {loudest}",
            entry.name
        );
        count += 1;
    }
    assert_eq!(count, 10);
}

/// `cargo test -p studio-plugin --release bellwood_cpu -- --ignored --nocapture`
#[test]
#[ignore = "timing, run in release"]
fn bellwood_cpu_for_24_ringing_voices() {
    let seconds = 10.0;
    let mut bellwood = instance(BELLWOOD_ID);
    set(&mut bellwood, "Decay", 20_000.0);
    set(&mut bellwood, "Resonator", 1.0);
    set(&mut bellwood, "Motor", 0.5);
    let events: Vec<Event> = (0..24).map(|voice| on(36 + voice * 2, 0)).collect();
    let started = Instant::now();
    let audio = render(
        &mut bellwood,
        frames(seconds),
        &events,
        TransportInfo::default(),
    );
    let elapsed = started.elapsed().as_secs_f64();
    assert_clean(&audio);
    println!(
        "bellwood: 24 voices, {seconds} s rendered in {:.3} s ({:.2}% of real time)",
        elapsed,
        elapsed / seconds * 100.0
    );
}
