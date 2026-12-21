//! Dense demo benchmark: load, decode, compile and live render of Black Ice.
//!
//! Run with `cargo bench -p featherdaw --bench dense_demo`. Prints the
//! median of several runs for each setup step, then renders the whole song
//! in 256-frame callbacks the way the audio thread does and prints the
//! callback time at p50, p99 and max, the real-time factor, and a hash of the
//! output so a change that alters the audio shows up.

#![allow(clippy::expect_used, clippy::panic, reason = "bench")]

#[path = "../tests/demo_song/render.rs"]
#[allow(dead_code, reason = "the bench uses only part of the shared module")]
mod render;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use studio_core::{EngineCommand, EngineControl, PlayMode};
use studio_engine::Renderer;
use studio_engine::config::{DEFAULT_BUFFER_FRAMES, MAX_BLOCK_FRAMES};
use studio_plugin::{ProcessSetup, Registry};
use studio_project::{compile_offline, load_project};

const DEMO: &str = "../../assets/demo/black-ice.osp";
/// Runs of each setup step; the median is reported.
const SETUP_RUNS: usize = 9;
/// Whole-song renders; callback times from every run are pooled.
const RENDER_RUNS: usize = 3;
const PERCENT: usize = 100;
const OUTPUT_CHANNELS: usize = 2;
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

fn demo_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(DEMO)
}

fn median<T>(mut step: impl FnMut() -> T) -> Duration {
    let mut times: Vec<Duration> = (0..SETUP_RUNS)
        .map(|_| {
            let start = Instant::now();
            std::hint::black_box(step());
            start.elapsed()
        })
        .collect();
    times.sort_unstable();
    times[times.len() / 2]
}

fn main() {
    let path = demo_path();
    let load = median(|| load_project(&path).expect("load"));
    let project = load_project(&path).expect("load").project;
    let decode = median(|| render::pool(&project));
    let pool = render::pool(&project);
    let setup = ProcessSetup {
        sample_rate: render::RATE,
        max_block_frames: MAX_BLOCK_FRAMES,
    };
    let registry = Arc::new(Registry::with_builtins());
    let compile = median(|| compile_offline(&project, &pool, Arc::clone(&registry), setup));
    println!("dense_demo load    median {load:?}");
    println!("dense_demo decode  median {decode:?}");
    println!("dense_demo compile median {compile:?}");

    let block_frames = DEFAULT_BUFFER_FRAMES as usize;
    let mut block = vec![0.0_f32; block_frames * OUTPUT_CHANNELS];
    let mut times = Vec::new();
    let mut hash = FNV_OFFSET;
    let mut song_seconds = 0.0;
    for run in 0..RENDER_RUNS {
        let (song, commands) = compile_offline(&project, &pool, Arc::clone(&registry), setup);
        let callbacks = song_callbacks(&song, block_frames);
        let (mut renderer, mut handle) = Renderer::new(render::RATE, MAX_BLOCK_FRAMES);
        let start = [
            EngineCommand::SwapSong(Box::new(song)),
            EngineCommand::SetPlayMode(PlayMode::Song),
            EngineCommand::Play,
        ];
        for command in commands.into_iter().chain(start) {
            handle.send(command).expect("queue");
        }
        let mut run_hash = FNV_OFFSET;
        for _ in 0..callbacks {
            let begin = Instant::now();
            renderer.render(&mut block);
            times.push(begin.elapsed());
            handle.collect_garbage();
            for sample in &block {
                for byte in sample.to_bits().to_le_bytes() {
                    run_hash = (run_hash ^ u64::from(byte)).wrapping_mul(FNV_PRIME);
                }
            }
        }
        if run == 0 {
            hash = run_hash;
            song_seconds = (callbacks * block_frames) as f64 / f64::from(render::RATE);
        } else {
            assert_eq!(hash, run_hash, "renders differ between runs");
        }
    }
    times.sort_unstable();
    let at = |percent: usize| times[(times.len() - 1) * percent / PERCENT];
    let total: Duration = times.iter().sum();
    let budget = Duration::from_secs_f64(block_frames as f64 / f64::from(render::RATE));
    let realtime = song_seconds * RENDER_RUNS as f64 / total.as_secs_f64();
    println!(
        "dense_demo render {} callbacks of {block_frames} frames: mean {:?}, p50 {:?}, p99 {:?}, \
         max {:?}; budget {budget:?}; {realtime:.1}x real time",
        times.len(),
        total / times.len() as u32,
        at(50),
        at(99),
        at(PERCENT),
    );
    println!("dense_demo output hash {hash:016x} over {song_seconds:.2} s");
}

/// Callbacks that cover the song plus one second of tail.
fn song_callbacks(song: &studio_core::RenderSong, block_frames: usize) -> usize {
    let seconds_per_tick = 60.0 / song.tempo.0 / f64::from(studio_core::PPQ);
    let seconds = song.song_length.0 as f64 * seconds_per_tick + 1.0;
    (seconds * f64::from(render::RATE)) as usize / block_frames
}
