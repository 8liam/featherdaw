use super::TINES_ID;
use crate::builtin::instrument::hz;
use crate::builtin::probe::*;
use crate::layout::ValueOf;
use crate::{Event, EventKind, ParamId, Processor, ProcessorInstance, TransportInfo};

/// A Tines with every extra off: no bell, hammer, drive, tremolo or chorus,
/// and an open tone.
fn plain() -> ProcessorInstance {
    let mut tines = instance(TINES_ID);
    for (name, value) in [
        ("Bell", 0.0),
        ("Hammer", 0.0),
        ("Drive", 0.0),
        ("Tone", 20_000.0),
        ("Tremolo", 0.0),
        ("Chorus", 0.0),
        ("Release Noise", 0.0),
    ] {
        set(&mut tines, name, value);
    }
    tines
}

fn play(tines: &mut ProcessorInstance, seconds: f64, events: &[Event]) -> [Vec<f32>; 2] {
    let audio = render(tines, frames(seconds), events, TransportInfo::default());
    assert_clean(&audio);
    audio
}

fn left(tines: &mut ProcessorInstance, seconds: f64, events: &[Event]) -> Vec<f32> {
    let [left, _] = play(tines, seconds, events);
    left
}

fn window(samples: &[f32], from: f64, to: f64) -> &[f32] {
    &samples[frames(from)..frames(to)]
}

fn struck(key: u8, velocity: f32, frame: usize) -> Event {
    Event {
        offset: frame as u32,
        kind: EventKind::NoteOn(crate::NoteEvent {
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

#[test]
fn a_note_sounds_at_its_pitch() {
    let mut tines = plain();
    let audio = left(&mut tines, 0.6, &[on(57, 0)]);
    assert!(peak(&audio) > 0.1, "peak {}", peak(&audio));
    assert_pitch(pitch(window(&audio, 0.2, 0.5), 220.0), 220.0, 5.0);
}

#[test]
fn the_default_patch_plays_a_chord() {
    let mut tines = instance(TINES_ID);
    let events = [on(60, 0), on(64, 0), on(67, 0), on(71, 0)];
    let audio = left(&mut tines, 1.0, &events);
    let loudest = peak(&audio);
    assert!((0.1..0.95).contains(&loudest), "peak {loudest}");
}

#[test]
fn a_harder_strike_barks() {
    let ratio = |bark: f64| {
        let tone = |velocity: f32| {
            let mut tines = plain();
            set(&mut tines, "Bark", bark);
            set(&mut tines, "Tine", 1.0);
            // Quiet enough that the output's soft limit stays linear.
            set(&mut tines, "Level", 0.1);
            let audio = left(&mut tines, 0.3, &[struck(48, velocity, 0)]);
            brightness(window(&audio, 0.05, 0.25))
        };
        tone(1.0) / tone(0.3)
    };
    let clean = ratio(0.0);
    let barking = ratio(1.0);
    assert!((clean - 1.0).abs() < 0.05, "no bark: {clean}");
    assert!(barking > 1.5, "bark: {barking}");
}

#[test]
fn the_tonebar_is_mellower_than_the_tine() {
    let tone = |tine: f64| {
        let mut tines = plain();
        set(&mut tines, "Tine", tine);
        set(&mut tines, "Bark", 1.0);
        brightness(window(&left(&mut tines, 0.3, &[on(48, 0)]), 0.05, 0.25))
    };
    let bar = tone(0.0);
    let tine = tone(1.0);
    assert!(tine > bar * 1.5, "tine {tine} against tonebar {bar}");
}

#[test]
fn the_bell_adds_a_bright_partial() {
    let tone = |bell: f64| {
        let mut tines = plain();
        set(&mut tines, "Bell", bell);
        brightness(window(&left(&mut tines, 0.2, &[on(48, 0)]), 0.01, 0.1))
    };
    assert!(tone(1.0) > tone(0.0) * 2.0);
}

#[test]
fn autopan_moves_between_the_sides_and_tremolo_does_not() {
    let sides = |mode: f64| {
        let mut tines = plain();
        set(&mut tines, "Tremolo", 1.0);
        set(&mut tines, "Tremolo Rate", 4.0);
        set(&mut tines, "Tremolo Mode", mode);
        let [left, right] = play(&mut tines, 0.5, &[on(57, 0)]);
        // A quarter cycle in, the pan is hard right.
        let at = (window(&left, 0.0625, 0.07), window(&right, 0.0625, 0.07));
        (peak(at.0), peak(at.1))
    };
    let (left, right) = sides(1.0);
    assert!(left < right * 0.2, "autopan: left {left}, right {right}");
    let (left, right) = sides(0.0);
    assert!((left - right).abs() < 1e-6, "tremolo: {left} {right}");
}

#[test]
fn the_chorus_widens_the_sides() {
    let difference = |chorus: f64| {
        let mut tines = plain();
        set(&mut tines, "Chorus", chorus);
        let [left, right] = play(&mut tines, 0.5, &[on(57, 0)]);
        left.iter()
            .zip(&right)
            .map(|(l, r)| (l - r).abs())
            .fold(0.0, f32::max)
    };
    assert_eq!(difference(0.0), 0.0);
    assert!(difference(1.0) > 0.01);
}

#[test]
fn the_damper_thumps_on_release() {
    let tail = |noise: f64| {
        let mut tines = plain();
        set(&mut tines, "Release Noise", noise);
        set(&mut tines, "Release", 10.0);
        let audio = left(&mut tines, 0.5, &[on(57, 0), off(57, frames(0.2))]);
        peak(window(&audio, 0.22, 0.26))
    };
    let quiet = tail(0.0);
    let thump = tail(1.0);
    assert!(thump > quiet * 2.0, "thump {thump} against {quiet}");
}

#[test]
fn velocity_sets_the_level() {
    let loudness = |velocity: f32| {
        let mut tines = plain();
        set(&mut tines, "Bark", 0.0);
        set(&mut tines, "Velocity", 1.0);
        peak(&left(&mut tines, 0.3, &[struck(57, velocity, 0)]))
    };
    assert!(loudness(1.0) > loudness(0.2) * 2.0);
}

#[test]
fn high_keys_ring_shorter_than_low_ones() {
    let left_after = |key: u8| {
        let mut tines = plain();
        let audio = left(&mut tines, 2.0, &[on(key, 0)]);
        peak(window(&audio, 1.7, 2.0)) / peak(window(&audio, 0.05, 0.3))
    };
    assert!(left_after(84) < left_after(48) * 0.5);
}

#[test]
fn pitch_bend_moves_the_note() {
    let mut tines = plain();
    let bend = Event {
        offset: 0,
        kind: EventKind::PitchBend {
            channel: 0,
            value: 1.0,
        },
    };
    let audio = left(&mut tines, 0.5, &[bend, on(57, 0)]);
    let expected = hz(57.0 + crate::config::PITCH_BEND_RANGE_SEMITONES);
    assert_pitch(pitch(window(&audio, 0.2, 0.45), expected), expected, 5.0);
}

#[test]
fn silence_stays_silent_and_extremes_stay_finite() {
    let mut tines = instance(TINES_ID);
    assert_eq!(peak(&left(&mut tines, 0.3, &[])), 0.0);
    for high in [false, true] {
        let mut tines = instance(TINES_ID);
        set_all(&mut tines, high);
        set(&mut tines, "Release", 10.0);
        let mut events: Vec<Event> = (0..=127).step_by(7).map(|key| on(key, 0)).collect();
        events.push(Event {
            offset: frames(0.3) as u32,
            kind: EventKind::AllNotesOff,
        });
        let audio = left(&mut tines, 2.5, &events);
        assert_eq!(peak(&audio[frames(2.3)..]), 0.0, "high {high}");
    }
}

#[test]
fn more_notes_than_voices_steal_the_oldest() {
    let mut tines = plain();
    let events: Vec<Event> = (0..40).map(|n| on(40 + n, n as usize * 600)).collect();
    let audio = left(&mut tines, 1.0, &events);
    assert!(peak(&audio) > 0.1);
}

fn default_value(id: ParamId) -> f64 {
    super::params::SPECS[id.0 as usize].3
}

#[test]
fn the_editor_curves_stay_in_bounds_and_follow_the_settings() {
    let value: ValueOf<'_> = &default_value;
    for draw in [super::layout::strike_curve, super::layout::tremolo_curve] {
        let points = draw(value);
        assert!(points.len() > 2);
        assert!(
            points
                .iter()
                .all(|[x, y]| (0.0..=1.0).contains(x) && (0.0..=1.0).contains(y))
        );
    }
    let still = |id: ParamId| {
        if id.0 as usize == super::params::TREMOLO {
            0.0
        } else {
            default_value(id)
        }
    };
    let flat = super::layout::tremolo_curve(&still);
    assert!(flat.iter().all(|[_, y]| (*y - 1.0).abs() < 1e-6));
}

#[test]
fn every_factory_preset_plays_a_clean_note_and_survives_saving() {
    let registry = crate::Registry::with_builtins();
    let presets = crate::factory_presets(&registry).expect("presets build");
    let setup = crate::ProcessSetup {
        sample_rate: RATE,
        max_block_frames: BLOCK,
    };
    let mut count = 0;
    for (entry, preset) in presets
        .iter()
        .filter(|(entry, _)| entry.processor == TINES_ID)
    {
        let text = preset.to_json().expect("serializes");
        assert_eq!(&crate::Preset::from_json(&text).expect("parses"), preset);
        let mut tines = registry
            .instantiate(&preset.config, &setup)
            .expect("preset instantiates");
        let events = [on(60, 0), on(64, 0), on(67, 0), off(60, frames(0.5))];
        let audio = left(&mut tines, 0.8, &events);
        let loudest = peak(&audio);
        assert!(
            (0.05..0.95).contains(&loudest),
            "{}: peak {loudest}",
            entry.name
        );
        count += 1;
    }
    assert_eq!(count, 8);
}

/// A Tines driven hard, with tremolo and chorus, so every curve the fast
/// path replaces is in the output.
fn driven<M: crate::builtin::instrument::Maths>() -> super::Tines<M> {
    let mut tines = super::Tines::<M>::new();
    for (index, value) in [
        (super::params::BARK, 1.0),
        (super::params::PICKUP, 0.8),
        (super::params::BELL, 0.7),
        (super::params::DRIVE, 18.0),
        (super::params::TREMOLO, 0.6),
        (super::params::CHORUS, 0.7),
    ] {
        tines.set_param(ParamId(index as u32), value);
    }
    tines
}

#[test]
fn the_fast_curves_sound_as_the_libm_ones_did() {
    use crate::builtin::instrument::{Fast, Libm};
    let events: Vec<Event> = [(28, 1.0), (52, 0.4), (64, 0.9), (79, 0.7), (100, 1.0)]
        .into_iter()
        .enumerate()
        .flat_map(|(index, (key, velocity))| {
            let start = frames(0.2 * index as f64);
            [struck(key, velocity, start), off(key, start + frames(0.8))]
        })
        .collect();
    assert_matches_old(
        &mut driven::<Libm>(),
        &mut driven::<Fast>(),
        frames(2.5),
        &events,
    );
}
