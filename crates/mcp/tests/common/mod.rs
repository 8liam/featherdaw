#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    dead_code,
    reason = "test helpers"
)]

//! A raw JSON-RPC client that drives the `openstudio-mcp` binary over stdio.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use serde_json::{Value, json};

/// How long one reply may take. Renders and scans in debug builds are slow.
const REPLY_TIMEOUT: Duration = Duration::from_secs(120);

/// Temp dirs for config, cache and the sample library. Kept under /tmp so
/// the socket path stays short.
pub struct Sandbox {
    pub root: tempfile::TempDir,
}

impl Sandbox {
    pub fn new() -> Self {
        let root = tempfile::Builder::new()
            .prefix("osmcp")
            .tempdir_in("/tmp")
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
        let mut child = Command::new(env!("CARGO_BIN_EXE_openstudio-mcp"))
            .env("OPENSTUDIO_CONFIG_DIR", sandbox.config())
            .env("OPENSTUDIO_CACHE_DIR", sandbox.path("cache"))
            .env("OPENSTUDIO_MCP_LOG", "info")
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
        assert_eq!(result["serverInfo"]["name"], "openstudio-mcp");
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
