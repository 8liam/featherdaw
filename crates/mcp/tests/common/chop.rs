//! A synthesized voice and the sampling loop run on it: analyze, chop by
//! syllable, write a pattern with a roll, resample and chop the result.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::Client;

const RATE: u32 = 48_000;
/// Start, seconds and MIDI note of each sung syllable: C3, E3, G3 and E3.
const SYLLABLES: [(f64, f64, u8); 4] = [
    (0.10, 0.20, 48),
    (0.40, 0.25, 52),
    (0.80, 0.30, 55),
    (1.30, 0.40, 52),
];
/// Far enough into the song to be empty.
const START: u64 = 38_400;
/// Seconds of the hits: every quarter note at 120 BPM, then three 1/16 repeats of the last.
const EXPECTED: [f64; 7] = [0.0, 0.5, 1.0, 1.5, 1.625, 1.75, 1.875];
/// How far a detected onset may sit from its hit; the voice fades in, and
/// roll repeats are four times as far apart.
const ONSET_SLACK: f64 = 0.03;

/// Buzzing tones with soft edges and pauses between them.
pub fn write_voice(path: &Path) {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let rate = f64::from(RATE);
    let mut samples = vec![0.0_f64; 2 * RATE as usize];
    for (start, length, midi) in SYLLABLES {
        let hz = 440.0 * 2.0_f64.powf((f64::from(midi) - 69.0) / 12.0);
        for offset in 0..(length * rate) as usize {
            let time = offset as f64 / rate;
            let edge = (time.min(length - time) / 0.012).min(1.0);
            let tone: f64 = (1..=6)
                .map(|n| {
                    (std::f64::consts::TAU * hz * f64::from(n) * time).sin() / f64::from(n * n)
                })
                .sum();
            samples[(start * rate) as usize + offset] = 0.4 * edge * tone;
        }
    }
    let mut writer = hound::WavWriter::create(path, spec).unwrap();
    for sample in samples {
        writer.write_sample((sample * 32_000.0) as i16).unwrap();
    }
    writer.finalize().unwrap();
}

fn seconds(list: &Value) -> Vec<f64> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_f64().unwrap())
        .collect()
}

fn first_track(client: &mut Client) -> Value {
    client.call("project_snapshot", json!({}))["tracks"][0]["id"].clone()
}

/// Runs the loop on `voice`, a library file, and returns the resampled file.
pub fn check_chop_loop(client: &mut Client, voice: &Path) -> PathBuf {
    client.call("set_tempo", json!({"bpm": 120.0}));
    let source = json!({"from": "file", "path": voice});
    let found = client.call("analyze_audio", json!({"source": source}));
    let segments = found["segments"].as_array().unwrap();
    let notes: Vec<_> = segments
        .iter()
        .map(|segment| segment["note"].as_u64())
        .collect();
    assert_eq!(
        notes,
        SYLLABLES.map(|(_, _, midi)| Some(u64::from(midi))),
        "{found}"
    );

    let chopped = client.call(
        "chop_audio",
        json!({"source": source, "mixer_track": 4,
               "slices": [{"fade_out_ms": 10}, {"slice": 0, "semitones": 5, "formant": 3}]}),
    );
    let channel = chopped["channel"].clone();
    assert_eq!(chopped["slices"].as_array().unwrap().len(), 4, "{chopped}");
    assert_eq!(chopped["state"]["id"], channel, "readback: {chopped}");

    let written = client.call(
        "chop_pattern",
        json!({"channel": channel, "grid": 96, "length": 384,
               "order": {"mode": "sequence", "slices": [2, 0, 3, 1]},
               "rolls": [{"hit": 3, "repeats": 4, "semitones": 2}]}),
    );
    assert_eq!(written["slices"], json!([2, 0, 3, 1]), "{written}");
    assert_eq!(written["notes"], 7, "{written}");
    assert_eq!(
        written["state"]["lane"]["channel"], channel,
        "readback: {written}"
    );
    let track = first_track(client);
    let placed = client.call(
        "place_pattern_clips",
        json!({"clips": [{"track": track, "pattern": written["pattern"], "start": START}]}),
    );

    let bounced = client.call(
        "resample",
        json!({"source": {"from": "mixer_track", "track": 4}, "mode": "replace",
               "range": {"ticks": {"start": START, "end": START + 384}}}),
    );
    assert!(bounced["peak"].as_f64().unwrap() > 0.1, "{bounced}");
    assert_eq!(bounced["replaced"], placed["clips"], "{bounced}");
    assert_eq!(bounced["state"]["clips"][0]["start"], START, "{bounced}");

    // The new clip is a source itself. Its hits sit on the grid.
    let clip = json!({"from": "clip", "clip": bounced["clip"]});
    let heard = client.call(
        "analyze_audio",
        json!({"source": clip, "slicing": {"mode": "onsets"}}),
    );
    let onsets = seconds(&heard["onsets"]);
    for hit in EXPECTED {
        assert!(
            onsets.iter().any(|onset| (onset - hit).abs() < ONSET_SLACK),
            "no onset at {hit}: {onsets:?}"
        );
    }
    let again = client.call(
        "chop_audio",
        json!({"source": clip, "slicing": {"mode": "grid", "slices": 8}, "name": "Again"}),
    );
    assert_eq!(again["slices"].as_array().unwrap().len(), 8, "{again}");
    assert_eq!(again["state"]["name"], "Again", "{again}");
    PathBuf::from(bounced["path"].as_str().unwrap())
}

/// Turns `voice` into notes on a new synth, then again into the same lane.
pub fn check_voice_to_midi(client: &mut Client, voice: &Path) {
    client.call("set_tempo", json!({"bpm": 120.0}));
    let source = json!({"from": "file", "path": voice});
    let found = client.call(
        "audio_to_midi",
        json!({"source": source, "mode": "melodic"}),
    );
    let part = &found["parts"][0];
    assert_eq!(part["notes"], SYLLABLES.len(), "{found}");
    assert_eq!(found["state"]["id"], found["pattern"], "readback: {found}");
    let lane = |client: &mut Client| {
        let pattern = client.call("get_pattern", json!({"pattern": found["pattern"]}));
        pattern["lanes"][0]["notes"].as_array().unwrap().clone()
    };
    let notes = lane(client);
    assert_eq!(notes.len(), SYLLABLES.len(), "{notes:?}");
    for (note, (start, _, midi)) in notes.iter().zip(SYLLABLES) {
        assert_eq!(note["key"], midi, "{notes:?}");
        // 192 ticks a second at 120 BPM: within 10 ms.
        let off = note["start"].as_f64().unwrap() - start * 192.0;
        assert!(off.abs() <= 2.0, "{off} ticks off: {notes:?}");
    }
    let again = client.call(
        "audio_to_midi",
        json!({"source": source, "mode": "melodic", "grid": 24, "replace": true,
               "pattern": found["pattern"], "channel": part["channel"]}),
    );
    assert_eq!(again["pattern"], found["pattern"], "{again}");
    let snapped = lane(client);
    assert_eq!(snapped.len(), SYLLABLES.len(), "{snapped:?}");
    assert!(
        snapped
            .iter()
            .all(|note| note["start"].as_u64().unwrap() % 24 == 0),
        "{snapped:?}"
    );
}
