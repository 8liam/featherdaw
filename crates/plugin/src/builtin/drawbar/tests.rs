use std::time::Instant;

use realfft::RealFftPlanner;

use super::config::*;
use super::manual::{Rotating, Tabled, Wheels};
use super::params::*;
use super::{DRAWBAR_ID, Drawbar};
use crate::builtin::instrument::hz;
use crate::builtin::probe::*;
use crate::layout::ValueOf;
use crate::{Event, EventKind, ParamId, ProcessSetup, Processor, ProcessorInstance, TransportInfo};

/// Output level low enough that the output's soft limit stays linear, so
/// the spectrum shows only what the bank made.
const QUIET: f64 = 0.02;
/// FFT length for the spectrum checks.
const FFT: usize = 16_384;

const DRAWBAR_NAMES: [&str; DRAWBARS] = [
    "Drawbar 16'",
    "Drawbar 5 1/3'",
    "Drawbar 8'",
    "Drawbar 4'",
    "Drawbar 2 2/3'",
    "Drawbar 2'",
    "Drawbar 1 3/5'",
    "Drawbar 1 1/3'",
    "Drawbar 1'",
];

/// A Drawbar with every drawbar in and every extra off: no percussion,
/// click, leakage, scanner, drive, rotary, and an open tone.
fn plain() -> ProcessorInstance {
    let mut organ = instance(DRAWBAR_ID);
    for name in DRAWBAR_NAMES {
        set(&mut organ, name, 0.0);
    }
    for (name, value) in [
        ("Percussion", 0.0),
        ("Key Click", 0.0),
        ("Leakage", 0.0),
        ("Vibrato", 0.0),
        ("Drive", 0.0),
        ("Tone", 20_000.0),
        ("Rotary", 0.0),
        ("Level", QUIET),
    ] {
        set(&mut organ, name, value);
    }
    organ
}

fn play(organ: &mut ProcessorInstance, seconds: f64, events: &[Event]) -> [Vec<f32>; 2] {
    let audio = render(organ, frames(seconds), events, TransportInfo::default());
    assert_clean(&audio);
    audio
}

fn left(organ: &mut ProcessorInstance, seconds: f64, events: &[Event]) -> Vec<f32> {
    let [left, _] = play(organ, seconds, events);
    left
}

fn at(seconds: f64) -> usize {
    frames(seconds)
}

/// Blackman-Harris windowed magnitude spectrum of `samples`: its side
/// lobes sit near -92 dB, well under what the checks look for.
fn spectrum(samples: &[f32]) -> Vec<f64> {
    let length = samples.len();
    let fft = RealFftPlanner::<f64>::new().plan_fft_forward(length);
    let mut input: Vec<f64> = samples
        .iter()
        .enumerate()
        .map(|(index, &sample)| {
            let x = std::f64::consts::TAU * index as f64 / length as f64;
            let window = 0.358_75 - 0.488_29 * x.cos() + 0.141_28 * (2.0 * x).cos()
                - 0.011_68 * (3.0 * x).cos();
            f64::from(sample) * window
        })
        .collect();
    let mut output = fft.make_output_vec();
    fft.process(&mut input, &mut output).expect("fft");
    output.iter().map(|bin| bin.norm()).collect()
}

/// The strongest bin within two of `freq`.
fn level_at(spectrum: &[f64], length: usize, freq: f64) -> f64 {
    let centre = (freq * length as f64 / f64::from(RATE)).round() as usize;
    spectrum[centre.saturating_sub(2)..=(centre + 2).min(spectrum.len() - 1)]
        .iter()
        .fold(0.0, |peak, &bin| f64::max(peak, bin))
}

fn db(ratio: f64) -> f64 {
    20.0 * ratio.max(1e-12).log10()
}

/// The pitch a drawbar sounds for `key`, folded into the bank.
fn footage_hz(key: u8, bar: usize) -> f64 {
    let wheel = super::manual::wheel(usize::from(key), FOOTAGE_SEMITONES[bar]);
    hz(f64::from(LOWEST_WHEEL_KEY) + wheel as f64)
}

/// Spectrum of a held `key` from 0.2 s on.
fn held_spectrum(organ: &mut ProcessorInstance, key: u8) -> Vec<f64> {
    let audio = left(
        organ,
        0.2 + FFT as f64 / f64::from(RATE) + 0.01,
        &[on(key, 0)],
    );
    spectrum(&audio[at(0.2)..at(0.2) + FFT])
}

#[test]
fn each_drawbar_alone_sounds_its_footage_and_nothing_else() {
    let key = 69;
    for (bar, name) in DRAWBAR_NAMES.iter().enumerate() {
        let mut organ = plain();
        set(&mut organ, name, 8.0);
        let spectrum = held_spectrum(&mut organ, key);
        let own = level_at(&spectrum, FFT, footage_hz(key, bar));
        assert!(own > 1.0, "{name}: level {own}");
        for (other, other_name) in DRAWBAR_NAMES.iter().enumerate() {
            if other == bar {
                continue;
            }
            let stray = level_at(&spectrum, FFT, footage_hz(key, other));
            assert!(
                db(stray / own) < -50.0,
                "{name} leaks into {other_name}: {:.1} dB",
                db(stray / own)
            );
        }
    }
}

#[test]
fn eight_foot_alone_is_the_fundamental_only() {
    let mut organ = plain();
    set(&mut organ, "Drawbar 8'", 8.0);
    let spectrum = held_spectrum(&mut organ, 69);
    let fundamental = level_at(&spectrum, FFT, 440.0);
    for harmonic in [0.5, 2.0, 3.0, 4.0, 5.0] {
        let stray = level_at(&spectrum, FFT, 440.0 * harmonic);
        assert!(
            db(stray / fundamental) < -50.0,
            "harmonic {harmonic}: {:.1} dB",
            db(stray / fundamental)
        );
    }
}

#[test]
fn sixteen_and_eight_feet_sum_their_two_pitches_at_equal_level() {
    let mut organ = plain();
    set(&mut organ, "Drawbar 16'", 8.0);
    set(&mut organ, "Drawbar 8'", 8.0);
    let spectrum = held_spectrum(&mut organ, 69);
    let sub = level_at(&spectrum, FFT, 220.0);
    let fundamental = level_at(&spectrum, FFT, 440.0);
    assert!(
        db(sub / fundamental).abs() < 0.5,
        "{:.2} dB",
        db(sub / fundamental)
    );
    for stray in [660.0, 880.0, 1_320.0] {
        let level = level_at(&spectrum, FFT, stray);
        assert!(db(level / fundamental) < -50.0, "{stray} Hz");
    }
    // A drawbar step down is 3 dB quieter.
    set(&mut organ, "Drawbar 16'", 7.0);
    organ.processor.reset();
    let spectrum = held_spectrum(&mut organ, 69);
    let step = db(level_at(&spectrum, FFT, 220.0) / level_at(&spectrum, FFT, 440.0));
    assert!((step + DRAWBAR_STEP_DB).abs() < 0.3, "{step:.2} dB");
}

#[test]
fn two_keys_sharing_a_wheel_add_without_beating() {
    // Key 57's 8' and key 45's 4' are the same wheel: two contacts on one
    // shared phase accumulator sum to exactly twice the level.
    let level = |keys: &[u8]| {
        let mut organ = plain();
        set(&mut organ, "Drawbar 8'", 8.0);
        set(&mut organ, "Drawbar 4'", 8.0);
        let events: Vec<Event> = keys.iter().map(|&key| on(key, 0)).collect();
        let audio = left(
            &mut organ,
            0.2 + FFT as f64 / f64::from(RATE) + 0.01,
            &events,
        );
        let spectrum = spectrum(&audio[at(0.2)..at(0.2) + FFT]);
        level_at(&spectrum, FFT, hz(57.0))
    };
    let one = level(&[57]);
    let both = level(&[57, 45]);
    assert!((both / one - 2.0).abs() < 0.01, "{}", both / one);
}

/// The second harmonic of `key` against its fundamental, over 85 ms from
/// `from` seconds.
fn perc_ratio(audio: &[f32], key: u8, from: f64) -> f64 {
    let length = 4_096;
    let spectrum = spectrum(&audio[at(from)..at(from) + length]);
    let fundamental = level_at(&spectrum, length, hz(f64::from(key)));
    level_at(&spectrum, length, hz(f64::from(key) + 12.0)) / fundamental
}

#[test]
fn percussion_strikes_only_the_first_note_of_a_legato_phrase() {
    let mut organ = plain();
    set(&mut organ, "Drawbar 8'", 8.0);
    set(&mut organ, "Percussion", 1.0);
    let events = [
        on(60, 0),
        // Pressed while 60 is still held: no new percussion.
        on(67, at(1.2)),
        off(60, at(1.5)),
        off(67, at(1.5)),
        // All keys up, so this one strikes again.
        on(67, at(1.6)),
    ];
    let audio = left(&mut organ, 1.8, &events);
    let first = perc_ratio(&audio, 60, 0.02);
    let legato = perc_ratio(&audio, 67, 1.22);
    let fresh = perc_ratio(&audio, 67, 1.62);
    assert!(first > 0.3, "first {first}");
    assert!(legato < 0.01, "legato {legato}");
    assert!(fresh > 0.3, "fresh {fresh}");
    // The third harmonic choice moves it to 2 2/3'.
    let mut organ = plain();
    set(&mut organ, "Drawbar 8'", 8.0);
    set(&mut organ, "Percussion", 1.0);
    set(&mut organ, "Perc Harmonic", 1.0);
    let audio = left(&mut organ, 0.2, &[on(60, 0)]);
    let spectrum = spectrum(&audio[at(0.02)..at(0.02) + 4_096]);
    let third = level_at(&spectrum, 4_096, hz(79.0));
    let second = level_at(&spectrum, 4_096, hz(72.0));
    assert!(third > second * 20.0, "third {third}, second {second}");
}

#[test]
fn slow_percussion_rings_longer_and_soft_is_quieter() {
    let ratio = |decay: f64, volume: f64, from: f64| {
        let mut organ = plain();
        set(&mut organ, "Drawbar 8'", 8.0);
        set(&mut organ, "Percussion", 1.0);
        set(&mut organ, "Perc Decay", decay);
        set(&mut organ, "Perc Volume", volume);
        let audio = left(&mut organ, from + 0.1, &[on(60, 0)]);
        perc_ratio(&audio, 60, from)
    };
    assert!(ratio(1.0, 1.0, 0.5) > ratio(0.0, 1.0, 0.5) * 3.0);
    let soft = ratio(0.0, 0.0, 0.02) / ratio(0.0, 1.0, 0.02);
    assert!((soft - 0.5).abs() < 0.05, "soft {soft}");
}

#[test]
fn key_click_adds_a_burst_at_the_note_start() {
    let onset = |click: f64| {
        let mut organ = plain();
        set(&mut organ, "Drawbar 8'", 8.0);
        set(&mut organ, "Key Click", click);
        set(&mut organ, "Level", 0.3);
        let audio = left(&mut organ, 0.05, &[on(48, 0)]);
        // Energy of the first difference over the first 5 ms: the click is
        // far brighter than a 130 Hz sine.
        audio[..at(0.005)]
            .windows(2)
            .map(|pair| f64::from(pair[1] - pair[0]).powi(2))
            .sum::<f64>()
    };
    assert!(onset(1.0) > onset(0.0) * 10.0);
}

#[test]
fn leakage_lets_a_little_of_the_neighbouring_wheels_through() {
    let bleed = |leakage: f64| {
        let mut organ = plain();
        set(&mut organ, "Drawbar 8'", 8.0);
        set(&mut organ, "Leakage", leakage);
        let spectrum = held_spectrum(&mut organ, 69);
        db(level_at(&spectrum, FFT, hz(70.0)) / level_at(&spectrum, FFT, 440.0))
    };
    assert!(bleed(0.0) < -60.0, "off: {:.1} dB", bleed(0.0));
    let full = bleed(1.0);
    assert!((-40.0..-20.0).contains(&full), "full: {full:.1} dB");
}

/// The frequency between 0.5 and 10 Hz where `series`, sampled at
/// `rate` Hz, swings most.
fn strongest_rate(series: &[f64], rate: f64) -> f64 {
    let mean = series.iter().sum::<f64>() / series.len() as f64;
    let power = |freq: f64| {
        let (mut re, mut im) = (0.0, 0.0);
        for (index, value) in series.iter().enumerate() {
            let angle = std::f64::consts::TAU * freq * index as f64 / rate;
            re += (value - mean) * angle.cos();
            im += (value - mean) * angle.sin();
        }
        re * re + im * im
    };
    (10..=200)
        .map(|step| f64::from(step) * 0.05)
        .max_by(|a, b| power(*a).total_cmp(&power(*b)))
        .expect("rates")
}

/// RMS and pitch of `audio` over 20 ms windows every 10 ms from `from`.
fn modulation(audio: &[f32], from: f64, expected: f64) -> (Vec<f64>, Vec<f64>) {
    let hop = at(0.01);
    let width = at(0.02);
    let mut rms = Vec::new();
    let mut pitches = Vec::new();
    let mut start = at(from);
    while start + width <= audio.len() {
        let window = &audio[start..start + width];
        let energy = window.iter().map(|&x| f64::from(x).powi(2)).sum::<f64>();
        rms.push((energy / width as f64).sqrt());
        pitches.push(pitch(window, expected));
        start += hop;
    }
    (rms, pitches)
}

#[test]
fn the_rotary_horn_modulates_level_and_pitch_at_its_speed() {
    for speed in [1.5_f64, 3.5] {
        let mut organ = plain();
        set(&mut organ, "Drawbar 8'", 8.0);
        set(&mut organ, "Rotary", 1.0);
        set(&mut organ, "Balance", 1.0);
        set(&mut organ, "Horn Slow", speed.min(2.0));
        set(&mut organ, "Horn Fast", speed.max(3.0));
        set(&mut organ, "Speed", if speed > 2.0 { 1.0 } else { 0.0 });
        set(&mut organ, "Level", 0.05);
        organ.processor.reset();
        let expected = hz(93.0);
        let audio = left(&mut organ, 4.0, &[on(93, 0)]);
        let (rms, pitches) = modulation(&audio, 1.0, expected);
        let am = strongest_rate(&rms, 100.0);
        let fm = strongest_rate(&pitches, 100.0);
        assert!(
            (am - speed).abs() < 0.15,
            "level swings at {am} Hz, not {speed}"
        );
        assert!(
            (fm - speed).abs() < 0.15,
            "pitch swings at {fm} Hz, not {speed}"
        );
        let (low, high) = rms.iter().fold((f64::MAX, 0.0_f64), |(low, high), &value| {
            (low.min(value), high.max(value))
        });
        assert!(high > low * 1.5, "level swing {low} to {high}");
        let (low, high) = pitches
            .iter()
            .fold((f64::MAX, 0.0_f64), |(low, high), &value| {
                (low.min(value), high.max(value))
            });
        let cents = 1200.0 * (high / low).log2();
        assert!(cents > 5.0, "pitch swing {cents} cents");
    }
}

#[test]
fn without_the_rotary_the_level_stays_steady() {
    let mut organ = plain();
    set(&mut organ, "Drawbar 8'", 8.0);
    let audio = left(&mut organ, 2.0, &[on(93, 0)]);
    let (rms, _) = modulation(&audio, 0.5, hz(93.0));
    let (low, high) = rms.iter().fold((f64::MAX, 0.0_f64), |(low, high), &value| {
        (low.min(value), high.max(value))
    });
    assert!(high < low * 1.01, "level {low} to {high}");
}

#[test]
fn switching_speed_ramps_each_rotor_at_its_own_rate() {
    let mut organ = Drawbar::<Rotating>::new();
    organ.prepare(&ProcessSetup {
        sample_rate: RATE,
        max_block_frames: BLOCK,
    });
    let id = |index: usize| ParamId(index as u32);
    let horn = (SPECS[HORN_SLOW].3, SPECS[HORN_FAST].3);
    let drum = (SPECS[DRUM_SLOW].3, SPECS[DRUM_FAST].3);
    assert_eq!(organ.chain.horn.speed, horn.0);
    assert_eq!(organ.chain.drum.speed, drum.0);
    let speed_event = |frame: usize, value: f64| Event {
        offset: frame as u32,
        kind: EventKind::Param {
            id: id(SPEED),
            value,
        },
    };
    let run = |organ: &mut Drawbar<Rotating>, seconds: f64, events: &[Event]| {
        render_processor(organ, frames(seconds), events, TransportInfo::default());
        (organ.chain.horn.speed, organ.chain.drum.speed)
    };
    // Fraction of the way from slow to fast.
    let travel = |(slow, fast): (f64, f64), speed: f64| (speed - slow) / (fast - slow);

    // One horn ramp time after the switch: about 63% of the way.
    let horn_ramp = SPECS[HORN_RAMP].3 / 1_000.0;
    let (h, d) = run(&mut organ, horn_ramp, &[speed_event(0, FAST)]);
    let horn_travel = travel(horn, h);
    let drum_travel = travel(drum, d);
    assert!((horn_travel - 0.632).abs() < 0.03, "horn {horn_travel}");
    assert!(drum_travel < horn_travel * 0.5, "drum {drum_travel}");
    // Five drum ramp times later both have arrived.
    let (h, d) = run(&mut organ, SPECS[DRUM_RAMP].3 / 1_000.0 * 5.0, &[]);
    assert!(travel(horn, h) > 0.999 && travel(drum, d) > 0.99, "{h} {d}");
    // Braking back to slow takes longer than speeding up did.
    let (h, _) = run(&mut organ, horn_ramp, &[speed_event(0, 0.0)]);
    let braked = 1.0 - travel(horn, h);
    assert!(
        braked < horn_travel - 0.05 && braked > 0.3,
        "brake {braked}"
    );
}

#[test]
fn the_vibrato_moves_the_pitch_and_the_chorus_keeps_some_dry() {
    let swing = |mode: f64| {
        let mut organ = plain();
        set(&mut organ, "Drawbar 8'", 8.0);
        set(&mut organ, "Vibrato", mode);
        let expected = hz(81.0);
        let audio = left(&mut organ, 1.5, &[on(81, 0)]);
        let (_, pitches) = modulation(&audio, 0.3, expected);
        let (low, high) = pitches
            .iter()
            .fold((f64::MAX, 0.0_f64), |(low, high), &value| {
                (low.min(value), high.max(value))
            });
        (
            1200.0 * (high / low).log2(),
            strongest_rate(&pitches, 100.0),
        )
    };
    let (off, _) = swing(0.0);
    let (v1, _) = swing(1.0);
    let (v3, rate) = swing(3.0);
    assert!(off < 1.0, "off {off}");
    assert!(v1 > 5.0 && v3 > v1 * 2.0, "v1 {v1}, v3 {v3}");
    assert!((rate - SPECS[VIBRATO_RATE].3).abs() < 0.2, "rate {rate}");
}

#[test]
fn full_polyphony_plays_every_key_of_five_manual_octaves() {
    let mut organ = instance(DRAWBAR_ID);
    let events: Vec<Event> = (36..=96).map(|key| on(key, 0)).collect();
    let [left, right] = play(&mut organ, 0.5, &events);
    assert!(peak(&left) > 0.3 && peak(&right) > 0.3);
    // The bank reaches the lowest and highest keys at their own pitches.
    for key in [24_u8, 36, 96, 108] {
        let mut organ = plain();
        set(&mut organ, "Drawbar 8'", 8.0);
        let audio = left_of(&mut organ, key);
        let expected = hz(f64::from(key));
        assert_pitch(pitch(&audio[at(0.1)..at(0.3)], expected), expected, 3.0);
    }
}

fn left_of(organ: &mut ProcessorInstance, key: u8) -> Vec<f32> {
    left(organ, 0.35, &[on(key, 0)])
}

#[test]
fn the_default_patch_plays_a_chord() {
    let mut organ = instance(DRAWBAR_ID);
    let events = [on(60, 0), on(64, 0), on(67, 0), on(71, 0)];
    let loudest = peak(&left(&mut organ, 1.0, &events));
    assert!((0.1..0.95).contains(&loudest), "peak {loudest}");
}

#[test]
fn pitch_bend_and_tune_move_the_whole_bank() {
    let mut organ = plain();
    set(&mut organ, "Drawbar 8'", 8.0);
    set(&mut organ, "Tune", 12.0);
    let bend = Event {
        offset: 0,
        kind: EventKind::PitchBend {
            channel: 0,
            value: 1.0,
        },
    };
    let audio = left(&mut organ, 0.4, &[bend, on(57, 0)]);
    let expected = hz(57.0 + 12.0 + crate::config::PITCH_BEND_RANGE_SEMITONES);
    assert_pitch(pitch(&audio[at(0.1)..at(0.35)], expected), expected, 3.0);
}

#[test]
fn silence_stays_silent_and_extremes_stay_finite() {
    let mut organ = instance(DRAWBAR_ID);
    assert_eq!(peak(&left(&mut organ, 0.3, &[])), 0.0);
    for high in [false, true] {
        let mut organ = instance(DRAWBAR_ID);
        set_all(&mut organ, high);
        let mut events: Vec<Event> = (0..=127).step_by(5).map(|key| on(key, 0)).collect();
        events.push(Event {
            offset: frames(0.3) as u32,
            kind: EventKind::AllNotesOff,
        });
        // The preamp's DC blocker is the longest tail.
        let audio = left(&mut organ, 2.5, &events);
        assert_eq!(peak(&audio[frames(2.3)..]), 0.0, "high {high}");
    }
    // NaN falls back to each parameter's default.
    let mut organ = instance(DRAWBAR_ID);
    for id in 0..PARAM_COUNT {
        organ.processor.set_param(ParamId(id as u32), f64::NAN);
    }
    let audio = left(&mut organ, 0.5, &[on(60, 0), on(64, 0)]);
    assert!(peak(&audio) > 0.05);
}

#[test]
fn every_parameter_alone_at_its_limits_stays_finite() {
    for (id, spec) in SPECS.iter().enumerate() {
        for value in [spec.1, spec.2] {
            let mut organ = instance(DRAWBAR_ID);
            organ.processor.set_param(ParamId(id as u32), value);
            play(&mut organ, 0.2, &[on(36, 0), on(60, 0), on(96, 0)]);
        }
    }
}

fn default_value(id: ParamId) -> f64 {
    SPECS[id.0 as usize].3
}

#[test]
fn the_editor_curves_stay_in_bounds_and_follow_the_settings() {
    let value: ValueOf<'_> = &default_value;
    for draw in [
        super::layout::registration_curve,
        super::layout::percussion_curve,
        super::layout::horn_curve,
        super::layout::drum_curve,
    ] {
        let points = draw(value);
        assert!(points.len() > 2);
        assert!(
            points
                .iter()
                .all(|[x, y]| (0.0..=1.0).contains(x) && (0.0..=1.0).contains(y))
        );
    }
    // Percussion off draws flat at zero; all drawbars in draws flat.
    let flat = super::layout::percussion_curve(value);
    assert!(flat.iter().all(|[_, y]| *y == 0.0));
    let closed = |id: ParamId| {
        let index = id.0 as usize;
        if (DRAWBAR_FIRST..DRAWBAR_FIRST + DRAWBARS).contains(&index) {
            0.0
        } else {
            default_value(id)
        }
    };
    let quiet = super::layout::registration_curve(&closed);
    assert!(quiet.iter().all(|[_, y]| (*y - 0.5).abs() < 1e-6));
}

#[test]
fn every_factory_preset_plays_a_clean_chord_and_survives_saving() {
    let registry = crate::Registry::with_builtins();
    let presets = crate::factory_presets(&registry).expect("presets build");
    let setup = ProcessSetup {
        sample_rate: RATE,
        max_block_frames: BLOCK,
    };
    let mut count = 0;
    for (entry, preset) in presets
        .iter()
        .filter(|(entry, _)| entry.processor == DRAWBAR_ID)
    {
        let text = preset.to_json().expect("serializes");
        assert_eq!(&crate::Preset::from_json(&text).expect("parses"), preset);
        let mut organ = registry
            .instantiate(&preset.config, &setup)
            .expect("preset instantiates");
        let events = [on(48, 0), on(60, 0), on(64, 0), on(67, 0), off(60, at(0.5))];
        let loudest = peak(&left(&mut organ, 0.8, &events));
        assert!(
            (0.05..0.95).contains(&loudest),
            "{}: peak {loudest}",
            entry.name
        );
        count += 1;
    }
    assert_eq!(count, 10);
}

/// Offline render time of a ten-note chord held for ten seconds with the
/// default patch (scanner, preamp and rotary on). Run with
/// `cargo test -p studio-plugin --release -- --ignored --nocapture
/// drawbar_render_time`.
#[test]
#[ignore = "timing, run by hand in release"]
fn drawbar_render_time() {
    let mut organ = instance(DRAWBAR_ID);
    let events: Vec<Event> = [36, 43, 48, 52, 55, 60, 64, 67, 71, 74]
        .into_iter()
        .map(|key| on(key, 0))
        .collect();
    let seconds = 10.0;
    let mut best = f64::MAX;
    for _ in 0..5 {
        organ.processor.reset();
        let start = Instant::now();
        let audio = render(
            &mut organ,
            frames(seconds),
            &events,
            TransportInfo::default(),
        );
        best = best.min(start.elapsed().as_secs_f64());
        assert!(peak(&audio[0]) > 0.1);
    }
    println!(
        "drawbar: 10-note chord, {seconds} s at {RATE} Hz rendered in {:.1} ms ({:.2}% of real time)",
        best * 1_000.0,
        best / seconds * 100.0
    );
}

/// The default patch with every drawbar out, percussion, click and
/// leakage on, so the bank is as full as it gets.
fn full<W: Wheels>() -> Drawbar<W> {
    let mut organ = Drawbar::<W>::new();
    for bar in 0..DRAWBARS {
        organ.set_param(ParamId((DRAWBAR_FIRST + bar) as u32), DRAWBAR_MAX);
    }
    for (index, value) in [(PERCUSSION, 1.0), (KEY_CLICK, 1.0), (LEAKAGE, 1.0)] {
        organ.set_param(ParamId(index as u32), value);
    }
    organ
}

#[test]
fn the_rotating_wheels_sound_as_the_sine_table_did() {
    let mut events: Vec<Event> = [24, 36, 43, 48, 52, 55, 60, 64, 67, 71, 74, 96, 108, 127]
        .into_iter()
        .enumerate()
        .flat_map(|(index, key)| {
            let start = at(0.05 * index as f64);
            [on(key, start), off(key, start + at(1.5))]
        })
        .collect();
    events.push(Event {
        offset: at(1.0) as u32,
        kind: EventKind::PitchBend {
            channel: 0,
            value: 0.5,
        },
    });
    events.sort_by_key(|event| event.offset);
    assert_matches_old(
        &mut full::<Tabled>(),
        &mut full::<Rotating>(),
        at(3.0),
        &events,
    );
}
