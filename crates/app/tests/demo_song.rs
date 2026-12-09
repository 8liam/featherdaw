//! The bundled demo song: regenerating it, loading it and rendering it.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test"
)]

mod demo_song {
    pub mod builder;
    pub mod render;
}

use std::path::{Path, PathBuf};

use demo_song::builder::{
    self, BAR, BREAK_START, DROP_A_START, DROP_B_START, OUTRO_START, SONG_BARS, TEMPO,
};
use demo_song::render::{RATE, pool, render};
use std::sync::Arc;

use studio_engine::config::MAX_BLOCK_FRAMES;
use studio_plugin::{ProcessSetup, Registry};
use studio_project::{compile_offline, load_project, save_project};

const DEMO_FILE: &str = "night-drive.osp";
/// Quietest a beat of the drop may be.
const DROP_FLOOR_DB: f32 = -40.0;

fn demo_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/demo")
        .join(DEMO_FILE)
}

fn seconds_per_bar() -> f64 {
    4.0 * 60.0 / TEMPO
}

#[test]
#[ignore = "rewrites assets/demo; run it after changing the builder"]
fn regenerate_demo() {
    let project = builder::build(&Registry::with_builtins());
    let path = demo_path();
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    save_project(&project, &path).expect("save");
}

#[test]
fn committed_demo_matches_the_builder() {
    let dir = tempfile::tempdir().unwrap();
    let fresh = dir.path().join(DEMO_FILE);
    save_project(&builder::build(&Registry::with_builtins()), &fresh).expect("save");
    let committed = std::fs::read(demo_path()).expect("assets/demo file; run regenerate_demo");
    assert_eq!(
        std::fs::read(fresh).unwrap(),
        committed,
        "assets/demo is stale; run regenerate_demo"
    );
}

#[test]
fn demo_loads_and_every_sample_resolves() {
    let loaded = load_project(&demo_path()).expect("load");
    assert!(
        loaded.missing_samples.is_empty(),
        "{:?}",
        loaded.missing_samples
    );
    assert!(
        loaded
            .project
            .samples
            .iter()
            .all(|sample| sample.path.is_absolute() && sample.path.is_file())
    );
    assert!(!loaded.project.automation.is_empty());
    assert_eq!(loaded.project.tempo.0, TEMPO);
    let setup = ProcessSetup {
        sample_rate: RATE,
        max_block_frames: MAX_BLOCK_FRAMES,
    };
    let (song, processors) = compile_offline(
        &loaded.project,
        &pool(&loaded.project),
        Arc::new(Registry::with_builtins()),
        setup,
    );
    assert!(!processors.is_empty());
    assert!(song.song_length.0 >= SONG_BARS * BAR);
}

#[test]
#[ignore = "renders the whole song, about a minute in a debug build"]
fn demo_renders_clean_with_a_loud_drop() {
    let loaded = load_project(&demo_path()).expect("load");
    let dir = tempfile::tempdir().unwrap();
    let rendered = render(&loaded.project, &dir.path().join("demo.wav"));
    let bar = seconds_per_bar();
    eprintln!(
        "length {:.2} s, peak {:.4}, rms {:.4} ({:.1} dBFS), clipped samples {}",
        rendered.seconds(),
        rendered.peak(),
        rendered.rms(),
        20.0 * rendered.rms().log10(),
        rendered.clipped()
    );
    for bar_index in 0..SONG_BARS {
        let start = bar_index as f64 * bar;
        eprintln!(
            "bar {bar_index:2}: {:6.1} dB",
            rendered.db_between(start, start + bar)
        );
    }
    assert!(rendered.seconds() >= bar * SONG_BARS as f64);
    assert!(rendered.peak() < 1.0, "peak {}", rendered.peak());
    assert_eq!(rendered.clipped(), 0);
    let beat = bar / 4.0;
    for (name, from, to) in [
        ("drop A", DROP_A_START, BREAK_START),
        ("drop B", DROP_B_START, OUTRO_START),
    ] {
        let mut time = from as f64 * bar;
        while time + beat <= to as f64 * bar {
            let level = rendered.db_between(time, time + beat);
            assert!(
                level > DROP_FLOOR_DB,
                "{name} is silent at {time:.2} s: {level:.1} dB"
            );
            time += beat;
        }
    }
}
