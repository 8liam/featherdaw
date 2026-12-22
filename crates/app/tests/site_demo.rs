//! The dense demo song shown on the site: loading it, its arrangement and its render.
//!
//! Black Ice was composed through the headless MCP server, so there is no
//! builder to compare it with. These tests check the committed file itself.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test"
)]

mod demo_song {
    pub mod render;
}

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use demo_song::render::{RATE, pool, render};
use studio_core::{ClipSource, Project, Tick};
use studio_engine::config::MAX_BLOCK_FRAMES;
use studio_engine::{ExportOptions, RenderRange, TailMode, render_offline};
use studio_plugin::{ProcessSetup, Registry};
use studio_project::{compile_offline, load_project};

const DEMO_FILE: &str = "black-ice.osp";
const TEMPO: f64 = 102.5;
const BAR: u64 = 384;
const SONG_BARS: u64 = 56;
/// Section markers as (name, first bar).
const SECTIONS: [(&str, u64); 6] = [
    ("Intro", 0),
    ("Verse", 4),
    ("Hook", 12),
    ("Break", 28),
    ("Hook 2", 32),
    ("Outro", 48),
];
/// Bars the fade leaves audible; the last two sink into silence.
const AUDIBLE_BARS: u64 = 54;
/// Bars the site screenshot shows.
const SCREENSHOT_BARS: u64 = 24;
/// Fewest playlist tracks with a clip in any bar of the screenshot after the intro.
const MIN_BUSY_TRACKS: usize = 8;
/// Quietest a bar before the fade may be.
const BAR_FLOOR_DB: f32 = -30.0;
/// Bars of the first hook rendered for the golden output.
const GOLDEN_BARS: (u64, u64) = (12, 16);
/// FNV-1a over the bits of every rendered sample of `GOLDEN_BARS`.
/// Performance work must leave it alone; change it only for a deliberate
/// change to the sound, and say so in the commit.
const GOLDEN_HASH: u64 = 0xd24e_37e1_8839_730f;
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

fn demo_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/demo")
        .join(DEMO_FILE)
}

fn load() -> Project {
    let loaded = load_project(&demo_path()).expect("load");
    assert!(
        loaded.missing_samples.is_empty(),
        "{:?}",
        loaded.missing_samples
    );
    loaded.project
}

#[test]
fn demo_loads_from_factory_content_only() {
    let file = std::fs::read_to_string(demo_path()).expect("read");
    let saved: serde_json::Value = serde_json::from_str(&file).expect("json");
    let samples = saved["samples"].as_array().expect("samples");
    assert!(!samples.is_empty());
    for sample in samples {
        let path = sample["path"].as_str().expect("path");
        assert!(path.starts_with("pack:/"), "{path} is not a pack sample");
    }

    let project = load();
    assert_eq!(project.tempo.0, TEMPO);
    assert!(
        project
            .samples
            .iter()
            .all(|sample| sample.path.is_absolute() && sample.path.is_file())
    );
    let setup = ProcessSetup {
        sample_rate: RATE,
        max_block_frames: MAX_BLOCK_FRAMES,
    };
    let (song, processors) = compile_offline(
        &project,
        &pool(&project),
        Arc::new(Registry::with_builtins()),
        setup,
    );
    assert!(!processors.is_empty());
    assert!(song.song_length.0 >= SONG_BARS * BAR);
}

#[test]
fn demo_arrangement_is_dense_and_complete() {
    let project = load();
    let playlist = &project.playlist;
    let markers: Vec<_> = playlist
        .markers
        .iter()
        .map(|marker| (marker.name.as_str(), marker.at.0 / BAR))
        .collect();
    assert_eq!(markers, SECTIONS);

    let mut placed = HashSet::new();
    let (mut audio, mut automation) = (0, 0);
    for clip in &playlist.clips {
        match &clip.source {
            ClipSource::Pattern { pattern, .. } => {
                placed.insert(*pattern);
            }
            ClipSource::Audio { .. } => audio += 1,
            ClipSource::Automation { .. } => automation += 1,
        }
    }
    for pattern in &project.patterns {
        assert!(
            placed.contains(&pattern.id),
            "{} is never placed",
            pattern.name
        );
        assert!(
            pattern.lanes.iter().any(|lane| !lane.notes.is_empty()),
            "{} is empty",
            pattern.name
        );
    }
    assert!(audio > 0 && automation > 0);

    for track in &playlist.tracks {
        assert!(
            playlist.clips.iter().any(|clip| clip.track == track.id),
            "{} has no clips",
            track.name
        );
    }
    for bar in SECTIONS[1].1..SCREENSHOT_BARS {
        let (from, to) = (bar * BAR, (bar + 1) * BAR);
        let busy: HashSet<_> = playlist
            .clips
            .iter()
            .filter(|clip| clip.start.0 < to && clip.start.0 + clip.length.0 > from)
            .map(|clip| clip.track)
            .collect();
        assert!(
            busy.len() >= MIN_BUSY_TRACKS,
            "bar {} plays only {} tracks",
            bar + 1,
            busy.len()
        );
    }
}

#[test]
#[ignore = "renders the whole song, minutes in a debug build"]
fn demo_renders_clean_without_dead_bars() {
    let project = load();
    let dir = tempfile::tempdir().unwrap();
    let rendered = render(&project, &dir.path().join("demo.wav"));
    let bar = 4.0 * 60.0 / TEMPO;
    eprintln!(
        "length {:.2} s, peak {:.4}, rms {:.4}, clipped samples {}",
        rendered.seconds(),
        rendered.peak(),
        rendered.rms(),
        rendered.clipped()
    );
    assert!(rendered.seconds() >= bar * SONG_BARS as f64);
    assert_eq!(rendered.clipped(), 0);
    for index in 0..AUDIBLE_BARS {
        let start = index as f64 * bar;
        let level = rendered.db_between(start, start + bar);
        eprintln!("bar {:2}: {level:6.1} dB", index + 1);
        assert!(
            level > BAR_FLOOR_DB,
            "bar {} is dead: {level:.1} dB",
            index + 1
        );
    }
}

/// The render of the dense demo is bit-identical to the golden one. The
/// hash was taken on Apple silicon; other targets use another libm, whose
/// `sin` and `exp` round differently in the last bit, so they skip it.
#[test]
#[cfg_attr(
    not(all(target_os = "macos", target_arch = "aarch64")),
    ignore = "the golden hash is for the Apple silicon libm"
)]
fn demo_render_matches_the_golden_output() {
    let project = load();
    let setup = ProcessSetup {
        sample_rate: RATE,
        max_block_frames: MAX_BLOCK_FRAMES,
    };
    let (song, processors) = compile_offline(
        &project,
        &pool(&project),
        Arc::new(Registry::with_builtins()),
        setup,
    );
    let options = ExportOptions {
        tail: TailMode::Cut,
        range: Some(RenderRange {
            start: Tick(GOLDEN_BARS.0 * BAR),
            end: Tick(GOLDEN_BARS.1 * BAR),
        }),
        ..ExportOptions::default()
    };
    let audio = render_offline(&song, processors, RATE, &options, |_| {
        std::ops::ControlFlow::Continue(())
    })
    .expect("render")
    .expect("finished");
    let hash = audio.samples.iter().fold(FNV_OFFSET, |hash, sample| {
        sample
            .to_bits()
            .to_le_bytes()
            .iter()
            .fold(hash, |hash, byte| {
                (hash ^ u64::from(*byte)).wrapping_mul(FNV_PRIME)
            })
    });
    assert_eq!(
        hash,
        GOLDEN_HASH,
        "the demo renders differently: {hash:#018x} over {} samples",
        audio.samples.len()
    );
}
