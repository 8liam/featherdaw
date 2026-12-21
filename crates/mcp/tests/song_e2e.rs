#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test"
)]

//! Builds a whole song headlessly the way an agent would: every built-in
//! instrument on its own insert, every built-in effect on an insert, a bus,
//! sends, a sidechain, automation of tempo, pitch, volume and a parameter,
//! then renders it and checks the audio itself: finite, never subnormal, no
//! DC offset, no clipping, sound where notes play and silence once the
//! tails have died. A second test plays held notes across clip boundaries
//! and checks for clicks; a third feeds bad input and reads the errors.

mod common;

use std::path::Path;

use common::{Client, Sandbox};
use serde_json::{Value, json};

const BAR: u64 = 384;
const BEAT: u64 = 96;
const STEP: u64 = 24;
const RATE: f64 = 48_000.0;
/// How much larger a step at a clip boundary may be than inside a note. A
/// releasing voice and the next one overlap there, which can double the
/// slope; a click jumps by most of the amplitude, many times more.
const CLICK_RATIO: f32 = 3.0;

/// Every built-in instrument, with the key its notes play.
const INSTRUMENTS: [(&str, u8); 17] = [
    ("openstudio.synth", 60),
    ("openstudio.triosc", 62),
    ("openstudio.stack", 64),
    ("openstudio.kick", 36),
    ("openstudio.drums", 38),
    ("openstudio.sampler", 60),
    ("openstudio.slicer", 60),
    ("openstudio.pads", 36),
    ("openstudio.fm", 67),
    ("openstudio.atlas", 72),
    ("openstudio.prism", 55),
    ("openstudio.hexfm", 69),
    ("openstudio.strand", 57),
    ("openstudio.grain", 60),
    ("openstudio.stepbass", 36),
    ("openstudio.thump", 33),
    ("openstudio.xenology", 64),
];

/// Every built-in effect. Each goes on insert `1 + index % 17`.
const EFFECTS: [&str; 31] = [
    "openstudio.delay",
    "openstudio.eq",
    "openstudio.compressor",
    "openstudio.limiter",
    "openstudio.gate",
    "openstudio.filter",
    "openstudio.distortion",
    "openstudio.floorline",
    "openstudio.chorus",
    "openstudio.flanger",
    "openstudio.phaser",
    "openstudio.reverb",
    "openstudio.convolver",
    "openstudio.waveshaper",
    "openstudio.crusher",
    "openstudio.undertow",
    "openstudio.grainhaze",
    "openstudio.dustdeck",
    "openstudio.vocoder",
    "openstudio.pitch_shifter",
    "openstudio.pitch_corrector",
    "openstudio.tuner",
    "openstudio.stereo",
    "openstudio.shift",
    "openstudio.multiband",
    "openstudio.trisquash",
    "openstudio.maximizer",
    "openstudio.soft_clipper",
    "openstudio.transient",
    "openstudio.visualizer",
    "openstudio.spectrum",
];

/// Inserts 1 to 3 feed this bus.
const BUS: u64 = 20;
/// Insert 4 sends to this reverb return.
const RETURN: u64 = 21;
/// Tempo automation knob positions: 60 + 120 * value bpm.
const TEMPO_FROM: f64 = 0.55;
const TEMPO_TO: f64 = 0.6;
const TEMPO_MIN: f64 = 60.0;
const TEMPO_SPAN: f64 = 120.0;
/// Notes play over the first three bars; the fourth is left for tails.
const NOTES_END: u64 = 3 * BAR;
const SONG_END: u64 = 4 * BAR;

/// A stereo render read back as floats.
struct Audio {
    left: Vec<f32>,
    right: Vec<f32>,
}

impl Audio {
    fn read(path: &Path) -> Self {
        let mut reader = hound::WavReader::open(path).unwrap();
        let spec = reader.spec();
        assert_eq!(spec.channels, 2, "{spec:?}");
        assert_eq!(spec.sample_format, hound::SampleFormat::Float, "{spec:?}");
        let samples: Vec<f32> = reader.samples::<f32>().map(Result::unwrap).collect();
        Self {
            left: samples.iter().step_by(2).copied().collect(),
            right: samples.iter().skip(1).step_by(2).copied().collect(),
        }
    }

    fn channels(&self) -> [&[f32]; 2] {
        [&self.left, &self.right]
    }

    fn frames(&self) -> usize {
        self.left.len()
    }
}

fn frame(seconds: f64) -> usize {
    (seconds * RATE).round() as usize
}

fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |peak, s| peak.max(s.abs()))
}

fn rms(samples: &[f32]) -> f32 {
    let power = samples.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>();
    (power / samples.len().max(1) as f64).sqrt() as f32
}

fn db(level: f32) -> f32 {
    20.0 * level.max(1.0e-12).log10()
}

/// Seconds from the song start to `tick` while the tempo ramps linearly
/// from `from` to `to` bpm over `ramp` ticks, then holds.
fn ramp_seconds(tick: u64, from: f64, to: f64, ramp: u64) -> f64 {
    let per_tick = |bpm: f64| 60.0 / (bpm * BEAT as f64);
    let inside = tick.min(ramp) as f64;
    let slope = (to - from) / ramp as f64;
    let ramped = 60.0 / (BEAT as f64 * slope) * ((from + slope * inside) / from).ln();
    ramped + tick.saturating_sub(ramp) as f64 * per_tick(to)
}

fn id(value: &Value, field: &str) -> u64 {
    value[field]
        .as_u64()
        .unwrap_or_else(|| panic!("no {field} in {value}"))
}

fn param_id(client: &mut Client, owner: &Value, name: &str) -> u64 {
    let params = client.call("get_processor_params", json!({"owner": owner}));
    params["params"]
        .as_array()
        .unwrap()
        .iter()
        .find(|param| param["name"] == name)
        .map(|param| param["id"].as_u64().unwrap())
        .unwrap_or_else(|| panic!("no {name} in {params}"))
}

/// Writes a mono 16-bit stream of `secs` seconds from `sample`.
fn write_wav(path: &Path, secs: f32, sample: impl Fn(f32) -> f32) {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: RATE as u32,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec).unwrap();
    for frame in 0..(secs * RATE as f32) as u32 {
        let value = sample(frame as f32 / RATE as f32).clamp(-1.0, 1.0);
        writer.write_sample((value * 20_000.0) as i16).unwrap();
    }
    writer.finalize().unwrap();
}

/// The notes one channel plays in the verse: eight beats with rising
/// velocity, a pan sweep, note expression with fine pitch and every glide
/// kind.
fn verse_notes(key: u8, pitched: bool) -> Value {
    let glides = ["off", "off", "portamento", "slide"];
    let notes: Vec<Value> = (0..8u64)
        .map(|beat| {
            let lift = if pitched {
                [0, 3, 7][beat as usize % 3]
            } else {
                0
            };
            json!({
                "start": beat * BEAT,
                "length": BEAT * 3 / 4,
                "key": key + lift,
                "velocity": 0.3 + 0.09 * beat as f64,
                "pan": -0.6 + 0.15 * beat as f64,
                "release": 0.4,
                "mod_x": 0.3,
                "mod_y": 0.7,
                "color": beat % 16,
                // Cents: a sweep from -50 to +50 across the bar.
                "fine_pitch": -50.0 + 100.0 / 7.0 * beat as f64,
                "glide": glides[beat as usize % glides.len()],
            })
        })
        .collect();
    json!(notes)
}

#[test]
fn a_full_song_renders_clean_audio() {
    let sandbox = Sandbox::new();
    let kick = sandbox.write_tone("Kick 01.wav", 55.0, 0.4, 12.0);
    let pad = sandbox.lib().join("Pad C.wav");
    write_wav(&pad, 2.0, |t| {
        (t * 261.63 * std::f32::consts::TAU).sin() * (-t * 0.5).exp()
    });
    let looped = sandbox.write_clicks("Loop 01.wav", 2.0, 0.25);
    sandbox.write_library_config();
    let mut client = Client::spawn(&sandbox);

    client.call("set_tempo", json!({"bpm": 128.0}));
    client.call("set_swing", json!({"amount": 0.2}));

    // One channel per built-in instrument, each on its own insert, plus a
    // plain sampler channel on master playing steps.
    let mut channels = Vec::new();
    for (index, (processor, _)) in INSTRUMENTS.iter().enumerate() {
        let added = client.call(
            "add_instrument_channel",
            json!({"processor": processor, "mixer_track": index + 1,
                   "name": processor.trim_start_matches("openstudio.")}),
        );
        channels.push(id(&added, "channel"));
    }
    let channel_of = |processor: &str| {
        let index = INSTRUMENTS
            .iter()
            .position(|(id, _)| *id == processor)
            .unwrap();
        channels[index]
    };
    client.call(
        "load_slicer_loop",
        json!({"channel": channel_of("openstudio.slicer"), "sample": looped}),
    );
    client.call(
        "load_drum_pad",
        json!({"channel": channel_of("openstudio.pads"), "pad": 0, "sample": kick}),
    );
    client.call(
        "load_grain_sample",
        json!({"channel": channel_of("openstudio.grain"), "sample": pad}),
    );
    let steps = id(
        &client.call(
            "add_sampler_channel",
            json!({"sample": kick, "name": "Steps"}),
        ),
        "channel",
    );

    // Two patterns: a two-bar verse and a one-bar drop of held notes.
    let verse = id(
        &client.call(
            "create_pattern",
            json!({"name": "Verse", "length_steps": 32}),
        ),
        "pattern",
    );
    let drop = id(
        &client.call(
            "create_pattern",
            json!({"name": "Drop", "length_steps": 16}),
        ),
        "pattern",
    );
    for ((processor, key), channel) in INSTRUMENTS.iter().zip(&channels) {
        let pitched = !matches!(
            *processor,
            "openstudio.kick" | "openstudio.drums" | "openstudio.pads" | "openstudio.slicer"
        );
        client.call(
            "write_notes",
            json!({"pattern": verse, "channel": channel, "notes": verse_notes(*key, pitched)}),
        );
        client.call(
            "write_notes",
            json!({"pattern": drop, "channel": channel,
                   "notes": [{"start": 0, "length": BAR - STEP, "key": key, "velocity": 1.0}]}),
        );
    }
    let written = client.call("get_pattern", json!({"pattern": verse}));
    let cents: Vec<f64> = written["lanes"][0]["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|note| note["fine_pitch"].as_f64().unwrap())
        .collect();
    assert!(
        (cents[0] + 50.0).abs() < 0.01 && (cents[7] - 50.0).abs() < 0.01,
        "fine pitch did not round-trip: {cents:?}"
    );
    let on_beats: Vec<bool> = (0..32).map(|step| step % 4 == 0).collect();
    client.call(
        "set_steps",
        json!({"pattern": verse, "channel": steps, "steps": on_beats, "velocity": 0.9}),
    );

    let snapshot = client.call("project_snapshot", json!({}));
    let tracks: Vec<u64> = snapshot["tracks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|track| track["id"].as_u64().unwrap())
        .collect();
    let placed = client.call(
        "place_pattern_clips",
        json!({"clips": [
            {"track": tracks[0], "pattern": verse, "start": 0},
            {"track": tracks[1], "pattern": drop, "start": 2 * BAR},
        ]}),
    );
    assert_eq!(placed["clips"].as_array().unwrap().len(), 2, "{placed}");

    // Every built-in effect on the inserts, a limiter on master.
    let mut slots = Vec::new();
    for (index, processor) in EFFECTS.iter().enumerate() {
        let added = client.call(
            "add_effect",
            json!({"track": 1 + index % INSTRUMENTS.len(), "processor": processor}),
        );
        slots.push(id(&added, "slot"));
    }
    client.call(
        "add_effect",
        json!({"track": 0, "processor": "openstudio.limiter"}),
    );

    // Routing: three inserts into a bus, a send to a reverb return and a
    // sidechain send.
    client.call(
        "set_mixer_track",
        json!({"track": BUS, "setting": {"setting": "name", "value": "Bus"}}),
    );
    for track in 1..=3 {
        client.call(
            "set_mixer_track",
            json!({"track": track, "setting": {"setting": "route_to", "value": BUS}}),
        );
    }
    client.call(
        "set_mixer_send",
        json!({"track": 4, "to": RETURN, "level": 0.5}),
    );
    client.call(
        "add_effect",
        json!({"track": RETURN, "processor": "openstudio.reverb"}),
    );
    client.call(
        "set_mixer_send",
        json!({"track": 5, "to": 3, "level": 1.0, "sidechain": true}),
    );
    client.call(
        "set_mixer_track",
        json!({"track": 0, "setting": {"setting": "volume", "value": 0.5}}),
    );

    // Automation: a tempo ramp over the song, fine pitch, a fade-in, a pan
    // sweep and a filter cutoff sweep.
    client.call(
        "create_automation",
        json!({"target": {"target": "tempo"},
               "points": [{"time": 0, "value": TEMPO_FROM}, {"time": SONG_END, "value": TEMPO_TO}],
               "place": {"track": tracks[4], "start": 0}}),
    );
    client.call(
        "create_automation",
        json!({"target": {"target": "channel_pitch", "channel": channel_of("openstudio.synth")},
               "points": [{"time": 0, "value": 0.5}, {"time": 2 * BAR, "value": 0.52, "curve": "smooth"}],
               "place": {"track": tracks[5], "start": 0}}),
    );
    client.call(
        "create_automation",
        json!({"target": {"target": "mixer_volume", "track": 2},
               "points": [{"time": 0, "value": 0.0}, {"time": BAR, "value": 0.8}],
               "place": {"track": tracks[6], "start": 0}}),
    );
    client.call(
        "create_automation",
        json!({"target": {"target": "channel_pan", "channel": channel_of("openstudio.fm")},
               "points": [{"time": 0, "value": 0.1}, {"time": 2 * BAR, "value": 0.9, "curve": "stairs", "tension": 0.5}],
               "place": {"track": tracks[7], "start": 0}}),
    );
    let filter = EFFECTS
        .iter()
        .position(|effect| *effect == "openstudio.filter")
        .unwrap();
    let owner = json!({"owner": "effect", "slot": slots[filter]});
    let cutoff = param_id(&mut client, &owner, "Cutoff");
    client.call(
        "create_automation",
        json!({"target": {"target": "processor_param", "owner": owner, "param": cutoff},
               "points": [{"time": 0, "value": 0.2}, {"time": SONG_END, "value": 0.9}],
               "place": {"track": tracks[8], "start": 0}}),
    );

    let info = client.call("project_info", json!({}));
    assert_eq!(info["song_length"], SONG_END, "{info}");
    assert_eq!(info["channels"], 4 + INSTRUMENTS.len() + 1, "{info}");

    // Save, open again and check nothing was lost.
    let saved = sandbox.path("song.osp");
    client.call("save_project", json!({"path": saved}));
    let before = client.call("project_snapshot", json!({}));
    client.call("open_project", json!({"path": saved}));
    assert_eq!(client.call("project_snapshot", json!({})), before);

    let wav = sandbox.path("song.wav");
    let rendered = client.call("render_wav", json!({"path": wav, "bit_depth": "float32"}));
    assert_eq!(rendered["silent"], false, "{rendered}");
    assert!(
        rendered["skipped_samples"].as_array().unwrap().is_empty(),
        "{rendered}"
    );
    let audio = Audio::read(&wav);
    check_song(&audio, &rendered);
}

fn check_song(audio: &Audio, rendered: &Value) {
    let tempo = |value: f64| TEMPO_MIN + TEMPO_SPAN * value;
    let (from, to) = (tempo(TEMPO_FROM), tempo(TEMPO_TO));
    let at = |tick| ramp_seconds(tick, from, to, SONG_END);
    // The tempo ramp sets the length: song plus the one second tail.
    let expected = at(SONG_END) + 1.0;
    let seconds = audio.frames() as f64 / RATE;
    assert!(
        (seconds - expected).abs() < 0.02,
        "{seconds} s, expected {expected} s: {rendered}"
    );

    for (side, samples) in ["left", "right"].iter().zip(audio.channels()) {
        let bad = samples.iter().filter(|s| !s.is_finite()).count();
        assert_eq!(bad, 0, "{side}: {bad} non-finite samples");
        let subnormal = samples.iter().filter(|s| s.is_subnormal()).count();
        assert_eq!(subnormal, 0, "{side}: {subnormal} subnormal samples");
        // The master limiter keeps every sample below full scale.
        assert!(peak(samples) < 1.0, "{side} clips: {}", peak(samples));
        let mean = samples.iter().map(|s| f64::from(*s)).sum::<f64>() / samples.len() as f64;
        assert!(
            mean.abs() < 1.0e-3,
            "{side}: DC offset {mean} against peak {}",
            peak(samples)
        );
    }

    // Sound on every beat while notes play.
    for beat in 0..NOTES_END / BEAT {
        let start = frame(at(beat * BEAT));
        let end = frame(at((beat + 1) * BEAT));
        let level = db(rms(&audio.left[start..end]));
        assert!(level > -40.0, "beat {beat} is quiet: {level:.1} dB");
    }
    // The tails die out: by the end of the render, over two seconds after
    // the last note, nothing is left playing.
    let last = &audio.left[audio.frames() - frame(0.25)..];
    let tail = db(peak(last).max(peak(&audio.right[audio.frames() - frame(0.25)..])));
    assert!(
        tail < -60.0,
        "a note still sounds {:.1} s after the last one ends: {tail:.1} dB",
        seconds - at(NOTES_END)
    );
}

/// Largest change between two neighbouring samples in `range`.
fn largest_step(samples: &[f32], range: std::ops::Range<usize>) -> f32 {
    let end = range.end.min(samples.len());
    (range.start.max(1)..end)
        .map(|n| (samples[n] - samples[n - 1]).abs())
        .fold(0.0, f32::max)
}

/// Held sine notes across back-to-back clips, and a clip that cuts its note
/// short, end and start without a click: no sample to sample step at a
/// boundary is much larger than inside a note.
#[test]
fn held_notes_cross_clip_boundaries_without_clicks() {
    let sandbox = Sandbox::new();
    let sine = sandbox.lib().join("Sine C.wav");
    write_wav(&sine, 8.0, |t| (t * 261.63 * std::f32::consts::TAU).sin());
    sandbox.write_library_config();
    let mut client = Client::spawn(&sandbox);
    client.call("set_tempo", json!({"bpm": 120.0}));
    // New channels feed master, which the default template leaves bare.
    let sampler = id(
        &client.call(
            "add_sampler_channel",
            json!({"sample": sine, "name": "Sine", "root_key": 60}),
        ),
        "channel",
    );
    let synth = id(
        &client.call(
            "add_instrument_channel",
            json!({"processor": "openstudio.synth"}),
        ),
        "channel",
    );
    let owner = json!({"owner": "channel", "channel": synth});
    let wave = param_id(&mut client, &owner, "Wave");
    client.call(
        "set_processor_param",
        json!({"owner": owner, "param": wave, "value": "Sine"}),
    );
    let pattern = id(
        &client.call("create_pattern", json!({"length_steps": 16})),
        "pattern",
    );
    for (channel, key) in [(sampler, 60), (synth, 67)] {
        client.call(
            "write_notes",
            json!({"pattern": pattern, "channel": channel,
                   "notes": [{"start": 0, "length": BAR, "key": key, "velocity": 0.8}]}),
        );
    }
    let track = client.call("project_snapshot", json!({}))["tracks"][0]["id"].clone();
    // Back to back at 0 and 1 bar, cut at 2.5 bars, then again at 3 bars.
    let starts = [(0, BAR), (BAR, BAR), (2 * BAR, BAR / 2), (3 * BAR, BAR)];
    let clips: Vec<Value> = starts
        .iter()
        .map(|(start, length)| {
            json!({"track": track, "pattern": pattern, "start": start, "length": length})
        })
        .collect();
    client.call("place_pattern_clips", json!({"clips": clips}));

    let wav = sandbox.path("boundaries.wav");
    client.call("render_wav", json!({"path": wav, "bit_depth": "float32"}));
    let audio = Audio::read(&wav);
    // 120 bpm: a bar is two seconds.
    let seconds_per_tick = 0.5 / BEAT as f64;
    let at = |tick: u64| frame(tick as f64 * seconds_per_tick);
    let inside = largest_step(&audio.left, at(BEAT)..at(3 * BEAT));
    assert!(inside > 0.001, "no sound inside the note: {inside}");
    let window = frame(0.01);
    for tick in [BAR, 2 * BAR, 2 * BAR + BAR / 2, 3 * BAR, 4 * BAR] {
        let around = at(tick).saturating_sub(window)..at(tick) + window;
        let step = largest_step(&audio.left, around);
        assert!(
            step <= inside * CLICK_RATIO,
            "click at tick {tick}: step {step} against {inside} inside a note"
        );
    }
    let end = &audio.left[audio.frames() - frame(0.2)..];
    assert_eq!(peak(end), 0.0, "a note rings past the song end");
}

/// Bad input gets an error that names the problem, and the server keeps
/// working after it.
#[test]
fn bad_song_input_gets_clear_errors() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    let channel = id(
        &client.call(
            "add_instrument_channel",
            json!({"processor": "openstudio.synth"}),
        ),
        "channel",
    );
    let pattern = id(
        &client.call("create_pattern", json!({"length_steps": 16})),
        "pattern",
    );
    let note = |fields: Value| {
        let mut note = json!({"start": 0, "length": 24, "key": 60});
        note.as_object_mut()
            .unwrap()
            .extend(fields.as_object().unwrap().clone());
        json!({"pattern": pattern, "channel": channel, "notes": [note]})
    };
    let cases = [
        (
            "set_tempo",
            json!({"bpm": 0.0}),
            "tempo 0 is outside 10..=522 bpm",
        ),
        (
            "add_instrument_channel",
            json!({"processor": "openstudio.nope"}),
            "list_processors gives the valid ids",
        ),
        (
            "add_instrument_channel",
            json!({"processor": "openstudio.reverb"}),
            "is not an instrument",
        ),
        (
            "add_effect",
            json!({"track": 1, "processor": "openstudio.synth"}),
            "is not an effect",
        ),
        (
            "write_notes",
            note(json!({"length": 0})),
            "notes[0]: length must be at least one tick",
        ),
        (
            "write_notes",
            note(json!({"key": 200})),
            "notes[0]: key 200 is above 127",
        ),
        (
            "write_notes",
            note(json!({"velocity": 5.0})),
            "velocity 5 is outside 0..=1",
        ),
        (
            "write_notes",
            note(json!({"pan": 3.0})),
            "pan 3 is outside -1..=1",
        ),
        (
            "write_notes",
            note(json!({"color": 99})),
            "note color 99 is not below 16",
        ),
        (
            "write_notes",
            note(json!({"glide": "wobble"})),
            "unknown variant `wobble`",
        ),
        (
            "write_notes",
            json!({"pattern": 999, "channel": channel, "notes": []}),
            "pattern 999 not found; valid pattern ids",
        ),
        (
            "set_mixer_track",
            json!({"track": 1, "setting": {"setting": "volume", "value": -1.0}}),
            "volume -1 is outside 0..=2",
        ),
        (
            "set_mixer_send",
            json!({"track": 1, "to": 99, "level": 1.0}),
            "mixer track 99 not found; valid mixer tracks: 0 (master) to 32",
        ),
        (
            "create_automation",
            json!({"target": {"target": "tempo"}, "points": [{"time": 0, "value": 0.5}]}),
            "automation needs at least 2 points",
        ),
        (
            "create_automation",
            json!({"target": {"target": "tempo"},
                   "points": [{"time": 0, "value": -3.0}, {"time": 10, "value": 0.5}]}),
            "points[0]: automation value -3 is outside 0..=1",
        ),
        (
            "render_wav",
            json!({"path": sandbox.path("x.wav"), "range": {"ticks": {"start": 100, "end": 50}}}),
            "range end 50 must be after its start 100",
        ),
        (
            "render_wav",
            json!({"path": sandbox.path("x.flac"), "bit_depth": "float32"}),
            "float32 is WAV only",
        ),
        ("render_wav", json!({"path": "relative.wav"}), "absolute"),
    ];
    for (tool, args, expected) in cases {
        let error = client
            .try_call(tool, args.clone())
            .expect_err(&format!("{tool} {args} succeeded"));
        assert!(error.contains(expected), "{tool} {args}: {error}");
        assert!(!error.contains("panicked"), "{tool}: {error}");
    }
    let state = client.call("connection_status", json!({}));
    assert_eq!(state["mode"], "headless", "{state}");
}
