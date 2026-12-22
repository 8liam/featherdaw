//! Seeded fuzz of command decoding and `apply`: commands generated from the
//! command schema, biased to small ids and edge values, must never panic,
//! and a project they leave behind must save and load back.
//!
//! `COMMAND_FUZZ_CASES` raises the case count for a longer local run.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test"
)]

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};
use studio_control::{Request, RequestPayload, apply, apply_batch, command_schema, decode_request};
use studio_core::Project;
use studio_project::{load_project, save_project};

/// Seed of the run. Change it to explore; failures print the command.
const SEED: u64 = 0x5EED_C0DE_F00D_0001;
/// Cases in a CI run.
const CASES: usize = 3_000;
/// Commands applied to one project before it starts over.
const RUN_LENGTH: usize = 40;
/// Deepest nesting the generator follows.
const MAX_DEPTH: usize = 8;
/// Song position fields. `MAX_SONG_TICKS` limits them to 9,999 bars, with
/// its own tests, so the generator stays inside it and spends its cases on
/// other inputs.
const SONG_FIELDS: [&str; 7] = [
    "at", "end", "fade_in", "fade_out", "length", "start", "time",
];
/// Last song position the generator writes.
const SONG_TICKS_MAX: i128 = studio_control::config::MAX_SONG_TICKS as i128;
/// Longest pattern the generator asks for, in steps. Shorter than the
/// 9,999-bar limit so `fill_steps` stays fast in a debug build.
const SONG_STEPS_MAX: i128 = 4_096;
/// Environment variable that sets the case count.
const CASES_VAR: &str = "COMMAND_FUZZ_CASES";
/// Environment variable that sets the seed.
const SEED_VAR: &str = "COMMAND_FUZZ_SEED";

/// xorshift64*: small, seeded, and the same on every platform.
struct Rng(u64);

impl Rng {
    fn step(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, bound: u64) -> u64 {
        self.step() % bound.max(1)
    }

    fn chance(&mut self, one_in: u64) -> bool {
        self.below(one_in) == 0
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len() as u64) as usize]
    }
}

/// Files the generated paths point at.
struct Files {
    _dir: tempfile::TempDir,
    wav: PathBuf,
    mid: PathBuf,
}

impl Files {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let wav = dir.path().join("tone.wav");
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: 48_000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut writer = hound::WavWriter::create(&wav, spec).unwrap();
        for frame in 0..4_800_i32 {
            writer.write_sample(((frame % 100) * 300) as i16).unwrap();
        }
        writer.finalize().unwrap();
        let mid = dir.path().join("missing.mid");
        Self {
            _dir: dir,
            wav,
            mid,
        }
    }

    fn path(&self, rng: &mut Rng) -> String {
        let choices = [
            self.wav.display().to_string(),
            self.wav.display().to_string(),
            self.mid.display().to_string(),
            "relative.wav".to_owned(),
            "/nonexistent/../etc/passwd".to_owned(),
            String::new(),
        ];
        rng.pick(&choices).clone()
    }
}

const PROCESSORS: [&str; 15] = [
    "openstudio.synth",
    "openstudio.sampler",
    "openstudio.reverb",
    "openstudio.delay",
    "openstudio.eq",
    "openstudio.stutter",
    "openstudio.slackline",
    "openstudio.weave",
    "openstudio.weave_synth",
    "openstudio.convolver",
    "openstudio.atlas",
    "openstudio.prism",
    "openstudio.slicer",
    "openstudio.drums",
    "openstudio.nope",
];

const STRINGS: [&str; 10] = [
    "",
    "a",
    "Kick",
    "4/4",
    "7/8",
    "0/0",
    "none",
    "Instruments/Synth/Clean Sine Sub",
    "ünïcødé ✓",
    "x/../../y",
];

struct Gen<'a> {
    rng: Rng,
    /// Ids in the current project, so commands often name real things.
    ids: Vec<(String, u64)>,
    defs: &'a Map<String, Value>,
    files: &'a Files,
}

impl Gen<'_> {
    fn value(&mut self, schema: &Value, name: &str, depth: usize) -> Value {
        let Some(object) = schema.as_object() else {
            return Value::Null;
        };
        if let Some(Value::String(target)) = object.get("$ref") {
            let key = target.rsplit('/').next().unwrap_or_default();
            let resolved = self.defs.get(key).cloned().unwrap_or(Value::Null);
            return self.value(&resolved, name, depth);
        }
        if let Some(constant) = object.get("const") {
            return constant.clone();
        }
        if let Some(Value::Array(choices)) = object.get("enum") {
            return self.rng.pick(choices).clone();
        }
        for key in ["oneOf", "anyOf"] {
            if let Some(Value::Array(choices)) = object.get(key) {
                let choice = self.rng.pick(choices).clone();
                let mut merged = object.clone();
                merged.remove(key);
                if let Value::Object(extra) = choice {
                    merged.extend(extra);
                }
                return self.value(&Value::Object(merged), name, depth);
            }
        }
        let kind = match object.get("type") {
            Some(Value::String(kind)) => kind.clone(),
            Some(Value::Array(kinds)) => {
                let non_null: Vec<&Value> = kinds.iter().filter(|kind| *kind != "null").collect();
                if non_null.is_empty() || self.rng.chance(6) {
                    "null".to_owned()
                } else {
                    (*self.rng.pick(&non_null))
                        .as_str()
                        .unwrap_or("null")
                        .to_owned()
                }
            }
            _ => return Value::Null,
        };
        if depth > MAX_DEPTH {
            return Value::Null;
        }
        match kind.as_str() {
            "object" => self.object(object, depth),
            "array" => self.array(object, name, depth),
            "integer" => self.integer(object, name),
            "number" => self.number(),
            "string" => self.string(name),
            "boolean" => Value::Bool(self.rng.chance(2)),
            _ => Value::Null,
        }
    }

    fn object(&mut self, object: &Map<String, Value>, depth: usize) -> Value {
        let required: Vec<&str> = object
            .get("required")
            .and_then(Value::as_array)
            .map(|items| items.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let mut out = Map::new();
        if let Some(Value::Object(properties)) = object.get("properties") {
            for (key, property) in properties {
                if required.contains(&key.as_str()) || self.rng.chance(2) {
                    // A tagged setting's value is named by its tag.
                    let name = match out.get("setting") {
                        Some(Value::String(tag)) if key == "value" => tag.clone(),
                        _ => key.clone(),
                    };
                    out.insert(key.clone(), self.value(property, &name, depth + 1));
                }
            }
        }
        Value::Object(out)
    }

    fn array(&mut self, object: &Map<String, Value>, name: &str, depth: usize) -> Value {
        if let Some(Value::Array(prefix)) = object.get("prefixItems") {
            let prefix = prefix.clone();
            return Value::Array(
                prefix
                    .iter()
                    .map(|item| self.value(item, name, depth + 1))
                    .collect(),
            );
        }
        let item = object.get("items").cloned().unwrap_or(Value::Null);
        let len = match self.rng.below(10) {
            0 => 0,
            1 => 64 + self.rng.below(200),
            _ => 1 + self.rng.below(4),
        };
        Value::Array(
            (0..len)
                .map(|_| self.value(&item, name, depth + 1))
                .collect(),
        )
    }

    fn integer(&mut self, object: &Map<String, Value>, name: &str) -> Value {
        let format = object.get("format").and_then(Value::as_str).unwrap_or("");
        let (min, max): (i128, i128) = match format {
            "uint8" => (0, u8::MAX.into()),
            "uint16" => (0, u16::MAX.into()),
            "uint32" => (0, u32::MAX.into()),
            "uint64" | "uint" => (0, u64::MAX.into()),
            "int8" => (i8::MIN.into(), i8::MAX.into()),
            "int16" => (i16::MIN.into(), i16::MAX.into()),
            "int32" => (i32::MIN.into(), i32::MAX.into()),
            _ => (i64::MIN.into(), i64::MAX.into()),
        };
        let min = object
            .get("minimum")
            .and_then(Value::as_i64)
            .map_or(min, i128::from)
            .max(min);
        let wanted = if name.contains("slot") {
            "effect"
        } else {
            name
        };
        let matching: Vec<u64> = self
            .ids
            .iter()
            .filter(|(kind, _)| {
                let singular = kind.trim_end_matches('s');
                !singular.is_empty() && wanted.contains(singular)
            })
            .map(|(_, id)| *id)
            .collect();
        if !matching.is_empty() && !self.rng.chance(4) {
            let id = i128::from(*self.rng.pick(&matching));
            return json!(u64::try_from(id.clamp(min, max)).unwrap_or(0));
        }
        let value: i128 = match self.rng.below(12) {
            0 => max,
            1 => max - 1,
            2 => min,
            3 => i128::from(self.rng.step() >> self.rng.below(64)),
            4 => -1,
            5 => 384 * i128::from(self.rng.below(64)),
            6 => 1 << (8 * (1 + self.rng.below(7))),
            _ => i128::from(self.rng.below(6)),
        };
        let max = if SONG_FIELDS.contains(&name) {
            max.min(SONG_TICKS_MAX)
        } else if name == "length_steps" {
            max.min(SONG_STEPS_MAX)
        } else {
            max
        };
        let value = value.clamp(min, max);
        if value < 0 {
            json!(i64::try_from(value).unwrap_or(i64::MIN))
        } else {
            json!(u64::try_from(value).unwrap_or(u64::MAX))
        }
    }

    fn number(&mut self) -> Value {
        let choices = [
            0.0, 0.5, 1.0, -1.0, 2.0, 120.0, 1e-45, -0.0, 1e38, 1e39, -1e39, 1e308, 4.0e9,
        ];
        json!(*self.rng.pick(&choices))
    }

    fn string(&mut self, name: &str) -> Value {
        let lower = name.to_ascii_lowercase();
        if ["path", "sample", "file", "dir"]
            .iter()
            .any(|key| lower.contains(key))
        {
            return Value::String(self.files.path(&mut self.rng));
        }
        if lower.contains("processor") || lower == "plugin" {
            return Value::String((*self.rng.pick(&PROCESSORS)).to_owned());
        }
        if self.rng.chance(20) {
            return Value::String("x".repeat(1 + self.rng.below(5_000) as usize));
        }
        Value::String((*self.rng.pick(&STRINGS)).to_owned())
    }
}

fn cases() -> usize {
    std::env::var(CASES_VAR)
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(CASES)
}

fn seed() -> u64 {
    std::env::var(SEED_VAR)
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(SEED)
}

fn round_trips(project: &Project, dir: &Path) -> Result<(), String> {
    let path = dir.join("fuzz.osp");
    save_project(project, &path).map_err(|error| format!("save: {error}"))?;
    load_project(&path)
        .map(|_| ())
        .map_err(|error| format!("load: {error}"))
}

#[test]
fn generated_commands_never_panic_and_always_save_and_load() {
    let schema = serde_json::to_value(command_schema()).unwrap();
    let defs = schema
        .get("$defs")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let files = Files::new();
    let out = tempfile::tempdir().unwrap();
    let mut generator = Gen {
        rng: Rng(seed() | 1),
        ids: Vec::new(),
        defs: &defs,
        files: &files,
    };
    let mut failures = Vec::new();
    let mut project = Project::new_default();
    let mut applied = 0_usize;
    let mut changed = false;
    let total = cases();
    for case in 0..total {
        if case % RUN_LENGTH == 0 {
            if changed && let Err(error) = round_trips(&project, out.path()) {
                failures.push(format!("case {case}: project stopped loading: {error}"));
            }
            project = Project::new_default();
            changed = false;
            generator.ids = ids_of(&project);
        }
        let value = generator.value(&schema, "", 0);
        let text = value.to_string();
        let line = json!({"id": case, "payload": {"command": value}}).to_string();
        let command = match catch_unwind(|| decode_request(&line)) {
            Err(_) => {
                failures.push(format!("case {case}: decode panicked: {text}"));
                continue;
            }
            Ok(Ok(Request {
                payload: RequestPayload::Command(command),
                ..
            })) => command,
            Ok(_) => continue,
        };
        let batch = generator.rng.chance(10);
        let before = project.clone();
        let outcome = catch_unwind(AssertUnwindSafe(|| {
            if batch {
                apply_batch(&mut project, None, vec![command.clone(), command]).map(|_| ())
            } else {
                apply(&mut project, command).map(|_| ())
            }
        }));
        match outcome {
            Err(_) => {
                failures.push(format!("case {case}: apply panicked: {text}"));
                project = before;
            }
            Ok(Ok(())) => {
                applied += 1;
                generator.ids = ids_of(&project);
                changed = true;
                if let Err(error) = round_trips(&project, out.path()) {
                    failures.push(format!("case {case}: {error} after {text}"));
                    project = before;
                }
            }
            Ok(Err(_)) => {}
        }
    }
    assert!(
        applied > total / 20,
        "only {applied} of {total} commands applied"
    );
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Every `id` in the project, with the name of the list holding it, such as
/// `channels` or `clips`.
fn ids_of(project: &Project) -> Vec<(String, u64)> {
    fn walk(value: &Value, list: &str, out: &mut Vec<(String, u64)>) {
        match value {
            Value::Object(map) => {
                for (key, item) in map {
                    if key == "id" {
                        out.extend(item.as_u64().map(|id| (list.to_owned(), id)));
                    }
                    walk(item, key, out);
                }
            }
            Value::Array(items) => items.iter().for_each(|item| walk(item, list, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(&serde_json::to_value(project).unwrap(), "", &mut out);
    out.sort_unstable();
    out.dedup();
    out
}
