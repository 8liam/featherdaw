#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    dead_code,
    reason = "test helpers"
)]

//! A raw JSON-RPC client that drives the `featherdaw-mcp` binary over stdio.

pub mod checks;
pub mod chop;

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use serde_json::{Value, json};

/// How long one reply may take. Renders and scans in debug builds are slow.
const REPLY_TIMEOUT: Duration = Duration::from_secs(120);

/// Temp dirs for config, cache and the sample library. Kept under /tmp on Unix
/// so the socket path stays short.
pub struct Sandbox {
    pub root: tempfile::TempDir,
}

impl Sandbox {
    pub fn new() -> Self {
        let mut builder = tempfile::Builder::new();
        builder.prefix("osmcp");
        let root = if cfg!(unix) {
            builder.tempdir_in("/tmp")
        } else {
            builder.tempdir()
        }
        .unwrap();
        for dir in ["config", "cache", "lib"] {
            std::fs::create_dir_all(root.path().join(dir)).unwrap();
        }
        Self { root }
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.root.path().join(name)
    }

    pub fn config(&self) -> PathBuf {
        self.path("config")
    }

    pub fn lib(&self) -> PathBuf {
        self.path("lib")
    }

    /// Registers the `lib` folder as the only library folder.
    pub fn write_library_config(&self) {
        let config = json!({
            "version": 1,
            "folders": [{"id": 1, "path": self.lib(), "display_name": "Test library"}],
        });
        std::fs::write(
            self.config().join("library.json"),
            serde_json::to_vec_pretty(&config).unwrap(),
        )
        .unwrap();
    }

    /// Writes a mono 16-bit sine with an exponential decay into `lib`.
    pub fn write_tone(&self, name: &str, hz: f32, secs: f32, decay: f32) -> PathBuf {
        let path = self.lib().join(name);
        write_tone(&path, hz, secs, decay);
        path
    }

    /// Writes a sine that glides from `from_hz` to `hz` over 60 ms, then
    /// decays over `secs`, like an 808, at `lib/<name>`, creating folders.
    pub fn write_glide(&self, name: &str, from_hz: f32, hz: f32, secs: f32) -> PathBuf {
        let path = self.lib().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let rate = 48_000u32;
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut writer = hound::WavWriter::create(&path, spec).unwrap();
        let mut phase = 0.0_f32;
        for frame in 0..(secs * rate as f32) as u32 {
            let t = frame as f32 / rate as f32;
            let freq = if t < 0.06 {
                from_hz + (hz - from_hz) * t / 0.06
            } else {
                hz
            };
            phase += std::f32::consts::TAU * freq / rate as f32;
            writer
                .write_sample((phase.sin() * (-t / 0.6).exp() * 20_000.0) as i16)
                .unwrap();
        }
        writer.finalize().unwrap();
        path
    }

    /// A small kit whose folder and file names disagree with the audio:
    /// a low tone under `snares/`, an 808 under `808s/`, a tone named
    /// `rain` under `Bass/` and a tone under `chants/`. Returns the paths
    /// in that order.
    pub fn write_class_kit(&self) -> [PathBuf; 4] {
        for folder in ["snares", "Bass", "chants"] {
            std::fs::create_dir_all(self.lib().join(folder)).unwrap();
        }
        // Rebuilt from components so the separators match what the server
        // reports on Windows, where "snares/SN 04.wav" keeps its slash.
        [
            self.write_tone("snares/SN 04.wav", 180.0, 0.3, 20.0),
            self.write_glide("808s/Boom.wav", 110.0, 55.0, 1.5),
            self.write_tone("Bass/rain.wav", 70.0, 1.5, 1.0),
            self.write_tone("chants/hey.wav", 320.0, 0.6, 4.0),
        ]
        .map(|path| path.components().collect())
    }

    /// Writes a mono 16-bit loop of short decaying clicks every `every`
    /// seconds into `lib`.
    pub fn write_clicks(&self, name: &str, secs: f32, every: f32) -> PathBuf {
        let path = self.lib().join(name);
        let rate = 48_000u32;
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut writer = hound::WavWriter::create(&path, spec).unwrap();
        let period = (every * rate as f32) as u32;
        for frame in 0..(secs * rate as f32) as u32 {
            let since = (frame % period) as f32;
            let sign = if frame % 2 == 0 { 1.0 } else { -1.0 };
            let value = (-since / (0.002 * rate as f32)).exp() * sign * 20_000.0;
            writer.write_sample(value as i16).unwrap();
        }
        writer.finalize().unwrap();
        path
    }
}

pub fn write_tone(path: &Path, hz: f32, secs: f32, decay: f32) {
    let rate = 48_000u32;
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec).unwrap();
    let frames = (secs * rate as f32) as u32;
    for frame in 0..frames {
        let t = frame as f32 / rate as f32;
        let value = (t * hz * std::f32::consts::TAU).sin() * (-t * decay).exp() * 20_000.0;
        writer.write_sample(value as i16).unwrap();
    }
    writer.finalize().unwrap();
}

/// Analyzes the kit from `Sandbox::write_class_kit` and checks that classes
/// follow the names and that the 808 reports A1 as its root.
pub fn check_class_kit(client: &mut Client, kit: &[PathBuf; 4]) {
    let [snare, boom, rain, chant] = kit;
    let analyzed = client.call("analyze_folder", json!({}));
    assert_eq!(analyzed["failed"], 0, "{analyzed}");
    let paths = |result: &Value| -> Vec<Value> {
        result["results"]
            .as_array()
            .unwrap()
            .iter()
            .map(|found| found["path"].clone())
            .collect()
    };
    let snares = client.call("search_samples", json!({"class": "snare"}));
    assert_eq!(paths(&snares), [json!(snare)], "{snares}");
    assert_eq!(snares["results"][0]["analysis"]["class_source"], "path");
    let basses = client.call("search_samples", json!({"class": "bass"}));
    assert_eq!(paths(&basses), [json!(boom)], "rain is fx: {basses}");
    let fx = client.call("search_samples", json!({"class": "fx"}));
    assert_eq!(paths(&fx), [json!(rain)], "{fx}");
    let vocals = client.call("search_samples", json!({"class": "vocal"}));
    assert_eq!(paths(&vocals), [json!(chant)], "{vocals}");

    let detail = client.call("sample_analysis", json!({"path": boom}));
    let analysis = &detail["analysis"];
    assert_eq!(analysis["class"], "808", "{detail}");
    assert_eq!(analysis["audio_class"], "808", "{detail}");
    assert_eq!(analysis["root_pitch"]["midi"], 33, "{detail}");
    assert_eq!(analysis["root_pitch"]["name"], "A1", "{detail}");
    assert!(analysis["root_pitch"]["cents"].as_f64().unwrap().abs() < 5.0);
    assert!(analysis["key"].is_null(), "one-shots have no key: {detail}");

    let in_a = client.call(
        "search_samples",
        json!({"class": "808", "key": {"root": "A", "mode": "minor"}}),
    );
    assert_eq!(paths(&in_a), [json!(boom)], "{in_a}");
    let in_d = client.call(
        "search_samples",
        json!({"class": "808", "key": {"root": "D", "mode": "minor"}}),
    );
    assert_eq!(in_d["matched"], 0, "{in_d}");
}

/// The server process and its reply stream.
pub struct Client {
    child: Child,
    stdin: ChildStdin,
    replies: Receiver<Value>,
    next_id: u64,
}

impl Client {
    /// Spawns the binary with config and cache pointed into `sandbox`.
    pub fn spawn(sandbox: &Sandbox) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_featherdaw-mcp"))
            .env("FEATHERDAW_CONFIG_DIR", sandbox.config())
            .env("FEATHERDAW_CACHE_DIR", sandbox.path("cache"))
            .env("FEATHERDAW_MCP_LOG", "info")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap();
        let stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        let (sender, replies) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                let value: Value = serde_json::from_str(&line)
                    .unwrap_or_else(|error| panic!("stdout is not JSON-RPC ({error}): {line}"));
                if sender.send(value).is_err() {
                    break;
                }
            }
        });
        let mut client = Self {
            child,
            stdin,
            replies,
            next_id: 0,
        };
        client.initialize();
        client
    }

    fn send(&mut self, message: &Value) {
        let mut line = serde_json::to_string(message).unwrap();
        line.push('\n');
        self.stdin.write_all(line.as_bytes()).unwrap();
        self.stdin.flush().unwrap();
    }

    /// Sends a request and waits for the reply with the same id.
    pub fn request(&mut self, method: &str, params: Value) -> Value {
        self.next_id += 1;
        let id = self.next_id;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        loop {
            let reply = self
                .replies
                .recv_timeout(REPLY_TIMEOUT)
                .unwrap_or_else(|_| panic!("no reply to {method}"));
            if reply["id"] == json!(id) {
                if let Some(error) = reply.get("error") {
                    panic!("{method} failed: {error}");
                }
                return reply["result"].clone();
            }
        }
    }

    fn initialize(&mut self) {
        let result = self.request(
            "initialize",
            json!({
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": {"name": "studio-mcp-test", "version": "0.0.1"},
            }),
        );
        assert_eq!(result["serverInfo"]["name"], "featherdaw-mcp");
        self.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
    }

    /// Tool names from tools/list.
    pub fn tool_names(&mut self) -> Vec<String> {
        let result = self.request("tools/list", json!({}));
        result["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|tool| tool["name"].as_str().unwrap().to_owned())
            .collect()
    }

    /// Calls a tool; returns `Ok(json)` or `Err(message)` for tool errors.
    pub fn try_call(&mut self, name: &str, args: Value) -> Result<Value, String> {
        let result = self.request("tools/call", json!({"name": name, "arguments": args}));
        let text = result["content"][0]["text"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        if result["isError"] == json!(true) {
            return Err(text);
        }
        Ok(serde_json::from_str(&text).unwrap_or(Value::String(text)))
    }

    /// Calls a tool that must succeed.
    pub fn call(&mut self, name: &str, args: Value) -> Value {
        self.try_call(name, args)
            .unwrap_or_else(|error| panic!("{name} failed: {error}"))
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// A saved project whose first pattern holds the last of two recorded note
/// passes, grouped as takes, as loop recording leaves it.
pub fn project_with_note_takes(sandbox: &Sandbox) -> std::path::PathBuf {
    use studio_core::{
        Edit, Note, NoteTake, PatternLane, Project, TakeGroup, TakeSource, Tick, apply,
    };
    let mut project = Project::new_default();
    let pattern = project.patterns[0].id;
    let channel = project.channels[0].id;
    let mut note = |key| Note {
        id: project.allocate_note_id(),
        start: Tick(0),
        length: Tick(24),
        key,
        velocity: 0.8,
        pan: 0.0,
        muted: false,
        expr: Default::default(),
    };
    let passes = [vec![note(60)], vec![note(64), note(67)]];
    apply(
        &mut project,
        Edit::AddNotes {
            pattern,
            channel,
            notes: passes[1].clone(),
        },
    )
    .unwrap();
    let group = TakeGroup {
        id: project.allocate_take_group_id(),
        active: 1,
        source: TakeSource::Notes {
            pattern,
            takes: passes
                .iter()
                .map(|notes| NoteTake {
                    lanes: vec![PatternLane {
                        channel,
                        notes: notes.clone(),
                    }],
                })
                .collect(),
        },
    };
    apply(&mut project, Edit::AddTakeGroup { group, index: 0 }).unwrap();
    let path = sandbox.path("takes.osp");
    studio_project::save_project(&project, &path).unwrap();
    path
}

/// Tempo of [`write_reference_song`].
pub const REFERENCE_BPM: f64 = 124.0;
/// Bars of chords alone that open [`write_reference_song`].
pub const REFERENCE_INTRO_BARS: usize = 8;

/// Writes a synthesized stereo 16-bit reference song to `path`: 124 BPM,
/// A minor, i-VI-III-VII with one chord per bar, eight bars of pad chords,
/// then eight with four-on-the-floor kick, back-beat snare, off-beat hats
/// and a root bass on every beat.
pub fn write_reference_song(path: &Path) {
    const RATE: u32 = 44_100;
    // Pad voicings and bass keys of Am, F, C, G.
    const LOOP: [([u8; 3], u8); 4] = [
        ([57, 60, 64], 45),
        ([57, 60, 65], 41),
        ([60, 64, 67], 48),
        ([55, 59, 62], 43),
    ];
    let hz = |key: u8| 440.0 * 2_f32.powf((f32::from(key) - 69.0) / 12.0);
    let beat = 60.0 / REFERENCE_BPM;
    let bars = REFERENCE_INTRO_BARS * 2;
    let length = ((bars as f64 * 4.0 * beat + 1.0) * f64::from(RATE)) as usize;
    let mut mix = vec![0.0_f32; length];
    let mut noise = 0x9E37_79B9_u32;
    let add = |mix: &mut Vec<f32>, start: f64, samples: &[f32]| {
        let offset = (start * f64::from(RATE)).round() as usize;
        for (index, value) in samples.iter().enumerate() {
            if let Some(slot) = mix.get_mut(offset + index) {
                *slot += value;
            }
        }
    };
    let tone = |freq: f32, secs: f64, amplitude: f32, attack: f32| -> Vec<f32> {
        let count = (secs * f64::from(RATE)) as usize;
        (0..count)
            .map(|index| {
                let t = index as f32 / RATE as f32;
                let rise = (t / attack).min(1.0);
                let fall = ((count - index) as f32 / (0.01 * RATE as f32)).min(1.0);
                amplitude * rise * fall * (std::f32::consts::TAU * freq * t).sin()
            })
            .collect()
    };
    let kick: Vec<f32> = (0..(0.25 * RATE as f32) as usize)
        .map(|index| {
            let t = index as f32 / RATE as f32;
            let freq = 50.0 + 90.0 * (-t * 30.0).exp();
            0.9 * (-t * 14.0).exp() * (std::f32::consts::TAU * freq * t).sin()
        })
        .collect();
    let mut burst = |secs: f32, decay: f32, amplitude: f32| -> Vec<f32> {
        (0..(secs * RATE as f32) as usize)
            .map(|index| {
                noise ^= noise << 13;
                noise ^= noise >> 17;
                noise ^= noise << 5;
                let white = noise as f32 / u32::MAX as f32 * 2.0 - 1.0;
                amplitude * (-(index as f32) / RATE as f32 * decay).exp() * white
            })
            .collect()
    };
    for bar in 0..bars {
        let start = bar as f64 * 4.0 * beat;
        let (voicing, bass) = LOOP[bar % LOOP.len()];
        for key in voicing {
            add(&mut mix, start, &tone(hz(key), 4.0 * beat, 0.12, 0.03));
        }
        if bar < REFERENCE_INTRO_BARS {
            continue;
        }
        for step in 0..4 {
            let at = start + step as f64 * beat;
            add(&mut mix, at, &kick);
            add(&mut mix, at, &tone(hz(bass), beat * 0.9, 0.35, 0.005));
            if step % 2 == 1 {
                let snare = burst(0.18, 20.0, 0.5);
                add(&mut mix, at, &snare);
            }
            let hat = burst(0.05, 80.0, 0.25);
            add(&mut mix, at + beat / 2.0, &hat);
        }
    }
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec).unwrap();
    for value in mix {
        let sample = (value.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16;
        writer.write_sample(sample).unwrap();
        writer.write_sample(sample).unwrap();
    }
    writer.finalize().unwrap();
}

/// Ticks in one 4/4 bar.
const RAP_BAR_TICKS: u64 = 384;
/// Ticks in one sixteenth.
const RAP_STEP_TICKS: u64 = 24;

/// Mixer inserts of a small rap beat built by [`rap_beat`].
pub struct RapBeat {
    pub kick: u64,
    pub bass: u64,
    pub snap: u64,
    pub hat: u64,
}

/// Builds a one-bar beat of sampler channels named Kick, 808, Snap and Hat,
/// each on its own mixer insert, through the tools. Returns the inserts.
pub fn rap_beat(sandbox: &Sandbox, client: &mut Client) -> RapBeat {
    let parts = [
        // name, sample hz, seconds, decay, hit every n steps
        ("Kick.wav", 55.0, 0.4, 12.0, 4),
        ("808.wav", 45.0, 1.5, 1.5, 8),
        ("Snap.wav", 2_500.0, 0.15, 40.0, 8),
        ("Hat.wav", 7_000.0, 0.08, 60.0, 2),
    ];
    let samples: Vec<_> = parts
        .iter()
        .map(|(name, hz, secs, decay, _)| sandbox.write_tone(name, *hz, *secs, *decay))
        .collect();
    sandbox.write_library_config();
    let snapshot = client.call("project_snapshot", json!({}));
    let pattern = snapshot["patterns"][0]["id"].as_u64().unwrap();
    let track = snapshot["tracks"][0]["id"].as_u64().unwrap();
    let mut inserts = Vec::new();
    for (sample, (_, _, _, _, every)) in samples.iter().zip(parts) {
        let channel = client.call("add_sampler_channel", json!({"sample": sample}))["channel"]
            .as_u64()
            .unwrap();
        let notes: Vec<_> = (0..16)
            .step_by(every)
            .map(
                |step| json!({"start": step * RAP_STEP_TICKS, "length": RAP_STEP_TICKS, "key": 60}),
            )
            .collect();
        client.call(
            "write_notes",
            json!({"pattern": pattern, "channel": channel, "notes": notes}),
        );
        let insert = client.call("assign_free_mixer_track", json!({"channel": channel}))["track"]
            .as_u64()
            .unwrap();
        inserts.push(insert);
    }
    let clips: Vec<_> = (0..4)
        .map(|bar| json!({"track": track, "pattern": pattern, "start": bar * RAP_BAR_TICKS}))
        .collect();
    client.call("place_pattern_clips", json!({"clips": clips}));
    RapBeat {
        kick: inserts[0],
        bass: inserts[1],
        snap: inserts[2],
        hat: inserts[3],
    }
}

/// The suggested pan of an insert in a `mix_analyze` result.
pub fn pan_after(analyzed: &Value, insert: u64) -> f64 {
    analyzed["report"]["tracks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|track| track["track"] == insert)
        .unwrap_or_else(|| panic!("no insert {insert}: {analyzed}"))["pan_after"]
        .as_f64()
        .unwrap()
}

/// A song in two marked sections at 120 BPM: "Verse" (bars 0 and 1) plays a
/// pad note per bar, "Drop" (bars 2 and 3) adds a lead note per bar on its
/// own mixer track. Returns the pad and lead mixer tracks.
pub fn verse_and_drop(sandbox: &Sandbox, client: &mut Client) -> (u64, u64) {
    let pad = sandbox.write_tone("Pad A.wav", 220.0, 2.0, 0.0);
    let lead = sandbox.write_tone("Lead A.wav", 440.0, 2.0, 0.0);
    sandbox.write_library_config();
    client.call("set_tempo", json!({"bpm": 120.0}));
    let mut channel = |sample: &Path| {
        let channel = client.call("add_sampler_channel", json!({"sample": sample}))["channel"]
            .as_u64()
            .unwrap();
        let track = client.call("assign_free_mixer_track", json!({"channel": channel}))["track"]
            .as_u64()
            .unwrap();
        (channel, track)
    };
    let ((pad, pad_track), (lead, lead_track)) = (channel(&pad), channel(&lead));
    let bars = json!([{"start": 0, "length": 384, "key": 60},
                      {"start": 384, "length": 384, "key": 60}]);
    let mut pattern = |name: &str, channels: &[u64]| {
        let pattern = client.call("create_pattern", json!({"name": name}))["pattern"]
            .as_u64()
            .unwrap();
        for channel in channels {
            client.call(
                "write_notes",
                json!({"pattern": pattern, "channel": channel, "notes": bars}),
            );
        }
        pattern
    };
    let (verse, drop) = (pattern("Verse", &[pad]), pattern("Drop", &[pad, lead]));
    let track = client.call("project_snapshot", json!({}))["tracks"][0]["id"]
        .as_u64()
        .unwrap();
    client.call(
        "place_pattern_clips",
        json!({"clips": [{"track": track, "pattern": verse, "start": 0},
                         {"track": track, "pattern": drop, "start": 768}]}),
    );
    client.call("add_time_marker", json!({"at": 0, "name": "Verse"}));
    client.call("add_time_marker", json!({"at": 768, "name": "Drop"}));
    (pad_track, lead_track)
}

/// Checks `pattern_stats` and `render_report` on the `verse_and_drop` song.
pub fn check_verse_and_drop(client: &mut Client, pad_track: u64, lead_track: u64) {
    let stats = client.call("pattern_stats", json!({}));
    let sections = stats["sections"].as_array().unwrap();
    let names: Vec<&str> = sections
        .iter()
        .map(|section| section["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Verse", "Drop"], "{stats}");
    assert_eq!(sections[0]["hits_per_bar"], 1.0, "{stats}");
    assert_eq!(sections[1]["hits_per_bar"], 2.0, "{stats}");
    assert_eq!(sections[1]["elements"].as_array().unwrap().len(), 2);
    assert_eq!(sections[1]["drum_hits_per_bar"], 0.0);
    assert_eq!(sections[1]["end_secs"], 8.0, "{stats}");
    let drop = stats["patterns"]
        .as_array()
        .unwrap()
        .iter()
        .find(|pattern| pattern["name"] == "Drop")
        .unwrap();
    assert_eq!(drop["overlaps"]["stacked_ticks"], 2, "{drop}");
    assert_eq!(drop["hits_per_bar"]["mean"], 2.0);

    let report = client.call("render_report", json!({}));
    let sections = report["sections"].as_array().unwrap();
    assert_eq!(sections.len(), 2, "{report}");
    let (verse, drop) = (&sections[0], &sections[1]);
    let lufs = |level: &Value| level["loudness_lufs"].as_f64();
    let (quiet, loud) = (
        lufs(&verse["master"]).unwrap(),
        lufs(&drop["master"]).unwrap(),
    );
    assert!(loud > quiet + 1.5, "drop {loud} vs verse {quiet}: {report}");
    let track = |section: &Value, index: u64| {
        section["tracks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|track| track["track"] == index)
            .cloned()
            .unwrap_or_else(|| panic!("no track {index}: {section}"))
    };
    assert!(lufs(&track(verse, pad_track)).is_some(), "{report}");
    assert!(lufs(&track(verse, lead_track)).is_none(), "{report}");
    assert!(lufs(&track(drop, lead_track)).is_some(), "{report}");
    assert_eq!(track(verse, lead_track)["playing"], false, "{report}");
    assert_eq!(track(drop, lead_track)["playing"], true, "{report}");
    assert!(report["whole_song"]["peak_dbfs"].as_f64().unwrap() > -20.0);

    // The master alone measures the same, without the track levels.
    let master = client.call("render_report", json!({"tracks": false}));
    assert_eq!(master["whole_song"], report["whole_song"], "{master}");
    assert_eq!(master["sections"][1]["master"], sections[1]["master"]);
    assert_eq!(master["sections"][1]["tracks"], json!([]), "{master}");
}

/// `render_wav` and `render_report` measure the same song to the same
/// integrated loudness: both sum stereo channel power before gating.
pub fn check_render_loudness_matches_report(sandbox: &Sandbox, client: &mut Client) {
    let wav = sandbox.path("loudness.wav");
    let rendered = client.call("render_wav", json!({"path": wav, "tail": "cut"}));
    let tempo = client.call("project_info", json!({}))["tempo_bpm"].clone();
    assert_eq!(rendered["measured"]["tempo_bpm"], tempo, "{rendered}");
    assert!(rendered["measured"].get("key").is_none(), "{rendered}");
    let measured = rendered["measured"]["loudness_lufs"]
        .as_f64()
        .unwrap_or_else(|| panic!("{rendered}"));
    let report = client.call("render_report", json!({"tracks": false}));
    let reported = report["whole_song"]["loudness_lufs"]
        .as_f64()
        .unwrap_or_else(|| panic!("{report}"));
    assert!(
        (measured - reported).abs() < 0.1,
        "render_wav {measured} LUFS vs render_report {reported} LUFS"
    );
}

/// Writes a small FL Studio 9 project: 120 BPM, a sampler "Kick" whose
/// sample is `sample` (an FL-style Windows path), a 3x Osc channel "Lead"
/// with one note in pattern 1, and pattern 1 placed once as an FL 9
/// pattern block.
pub fn write_flp(path: &Path, sample: &str) {
    fn data(events: &mut Vec<u8>, id: u8, payload: &[u8]) {
        events.push(id);
        events.push(u8::try_from(payload.len()).unwrap());
        events.extend(payload);
    }
    fn text(events: &mut Vec<u8>, id: u8, value: &str) {
        let mut bytes = value.as_bytes().to_vec();
        bytes.push(0);
        data(events, id, &bytes);
    }
    let mut events = Vec::new();
    text(&mut events, 199, "9.0.0");
    events.extend([66, 120, 0]);
    events.extend([64, 0, 0, 21, 0]);
    text(&mut events, 196, sample);
    text(&mut events, 192, "Kick");
    events.extend([64, 1, 0, 21, 2]);
    text(&mut events, 201, "3x Osc");
    text(&mut events, 192, "Lead");
    let mut note = 0u32.to_le_bytes().to_vec();
    note.extend([0, 0x40, 1, 0]);
    note.extend(96u32.to_le_bytes());
    note.extend([60, 0, 0, 0, 120, 0, 64, 0, 64, 100, 128, 128]);
    events.extend([65, 1, 0]);
    data(&mut events, 224, &note);
    let mut item = 0u32.to_le_bytes().to_vec();
    item.extend([0, 0, 0, 0x60]);
    item.extend(384u32.to_le_bytes());
    item.extend(998u16.to_le_bytes());
    item.extend([0, 0, 120, 0, 0x40, 0, 64, 100, 128, 128]);
    item.extend((-1.0f32).to_le_bytes());
    item.extend((-1.0f32).to_le_bytes());
    data(&mut events, 233, &item);
    let mut file = b"FLhd".to_vec();
    file.extend(6u32.to_le_bytes());
    file.extend([0, 0, 2, 0, 96, 0]);
    file.extend(b"FLdt");
    file.extend(u32::try_from(events.len()).unwrap().to_le_bytes());
    file.extend(events);
    std::fs::write(path, file).unwrap();
}
