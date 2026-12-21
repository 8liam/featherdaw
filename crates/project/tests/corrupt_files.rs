//! Damaged `.osp` files must fail to load with an error, never panic, and a
//! damaged file that still loads must compile without panicking.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::Value;
use studio_core::SamplePool;
use studio_plugin::{ProcessSetup, Registry};
use studio_project::{compile_offline, load_project};

/// Projects the mutations start from, relative to the workspace root.
const SOURCES: [&str; 5] = [
    "assets/demo/night-drive.osp",
    "assets/demo/black-ice.osp",
    "crates/project/tests/fixtures/alpha1-screens.osp",
    "crates/project/tests/fixtures/v2-instrument-effect.osp",
    "crates/project/tests/fixtures/v3-night-drive.osp",
];
/// Truncation points per file.
const CUTS: usize = 64;
/// Random single-byte changes per file.
const FLIPS: usize = 64;
/// Most number and array fields replaced per file.
const FIELDS: usize = 96;
/// What a number field is replaced with: integer zero, negative, `u32` and
/// `u64` maxima, then fractional and far past every float range.
fn numbers() -> Vec<Value> {
    vec![
        Value::from(0),
        Value::from(-1),
        Value::from(u32::MAX),
        Value::from(u64::MAX),
        Value::from(0.5),
        Value::from(1.0e300),
        Value::from(-1.0e300),
    ]
}
const SETUP: ProcessSetup = ProcessSetup {
    sample_rate: 48_000,
    max_block_frames: 512,
};

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A small deterministic random sequence.
struct XorShift(u64);

impl XorShift {
    fn step(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, bound: usize) -> usize {
        (self.step() % bound as u64) as usize
    }
}

/// Loads `bytes` from a file and compiles the project if it loads. Returns
/// whether loading succeeded, or the panic message.
struct Checker {
    path: PathBuf,
    registry: Arc<Registry>,
    pool: SamplePool,
    panics: Vec<String>,
    /// Damaged files that loaded and compiled.
    compiled: usize,
}

#[allow(clippy::expect_used, reason = "test helper")]
impl Checker {
    fn check(&mut self, label: &str, bytes: &[u8]) -> bool {
        std::fs::write(&self.path, bytes).expect("write mutated project");
        let path = &self.path;
        let registry = &self.registry;
        let pool = &self.pool;
        let outcome = catch_unwind(AssertUnwindSafe(|| match load_project(path) {
            Ok(loaded) => {
                compile_offline(&loaded.project, pool, Arc::clone(registry), SETUP);
                true
            }
            Err(_) => false,
        }));
        let loaded = outcome.unwrap_or_else(|_| {
            self.panics.push(label.to_owned());
            false
        });
        self.compiled += usize::from(loaded);
        loaded
    }
}

/// JSON pointers to every number and array in `value`.
fn fields(value: &Value, pointer: String, out: &mut Vec<String>) {
    match value {
        Value::Number(_) => out.push(pointer),
        Value::Array(items) => {
            out.push(pointer.clone());
            for (index, item) in items.iter().enumerate() {
                fields(item, format!("{pointer}/{index}"), out);
            }
        }
        Value::Object(map) => {
            for (key, item) in map {
                let key = key.replace('~', "~0").replace('/', "~1");
                fields(item, format!("{pointer}/{key}"), out);
            }
        }
        _ => {}
    }
}

#[test]
fn damaged_project_files_fail_cleanly_and_never_panic() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut checker = Checker {
        path: dir.path().join("damaged.osp"),
        registry: Arc::new(Registry::with_builtins()),
        pool: SamplePool::new(),
        panics: Vec::new(),
        compiled: 0,
    };
    let mut random = XorShift(0x9e37_79b9_7f4a_7c15);
    for source in SOURCES {
        let bytes = std::fs::read(workspace_root().join(source)).expect("read source project");
        assert!(checker.check(source, &bytes), "{source} loads intact");

        // Every strict prefix is incomplete JSON.
        let content = bytes.trim_ascii_end().len();
        for cut in 0..CUTS {
            let at = cut * content / CUTS;
            let loaded = checker.check(&format!("{source} cut at {at}"), &bytes[..at]);
            assert!(!loaded, "{source} cut at {at} loaded");
        }

        for _ in 0..FLIPS {
            let mut damaged = bytes.clone();
            let at = random.below(damaged.len());
            damaged[at] = random.step() as u8;
            checker.check(&format!("{source} byte {at} = {}", damaged[at]), &damaged);
        }

        let project: Value = serde_json::from_slice(&bytes).expect("source is JSON");
        let mut pointers = Vec::new();
        fields(&project, String::new(), &mut pointers);
        let stride = pointers.len().div_ceil(FIELDS).max(1);
        for pointer in pointers.iter().step_by(stride) {
            let original = project.pointer(pointer).expect("pointer exists");
            let replacements: Vec<Value> = match original {
                Value::Array(_) => vec![Value::Array(Vec::new())],
                _ => numbers(),
            };
            for replacement in replacements {
                let mut damaged = project.clone();
                *damaged.pointer_mut(pointer).expect("pointer exists") = replacement.clone();
                let text = serde_json::to_vec(&damaged).expect("serializes");
                checker.check(&format!("{source} {pointer} = {replacement}"), &text);
            }
        }
    }
    eprintln!("{} damaged files loaded and compiled", checker.compiled);
    // The intact sources count too; most value changes must still load, or
    // the compile path goes untested.
    assert!(
        checker.compiled > 10 * SOURCES.len(),
        "too few damaged files loaded"
    );
    assert!(
        checker.panics.is_empty(),
        "{} damaged files panicked:\n{}",
        checker.panics.len(),
        checker.panics.join("\n")
    );
}
