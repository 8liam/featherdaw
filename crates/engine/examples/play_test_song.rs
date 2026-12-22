//! Plays a generated four bar drum pattern on the default device.
//!
//! Arguments, all optional: seconds to play, buffer frames, master gain.
//! `play_test_song 600 128 0.01` is the quiet soak test.

use std::error::Error;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use studio_core::{
    Bpm, EngineCommand, EngineControl, PPQ, RenderChannel, RenderMixerTrack, RenderNote,
    RenderPattern, RenderSong, SampleBuffer, Tick,
};
use studio_engine::{AudioEngine, EngineConfig};

/// With `alloc-check`, an allocation in the audio callback aborts the process.
#[cfg(feature = "alloc-check")]
#[global_allocator]
static ALLOCATOR: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

const DEFAULT_SECONDS: u64 = 8;
const DEFAULT_GAIN: f32 = 1.0;
const POLL: Duration = Duration::from_millis(50);
const BARS: u64 = 4;
const STEP: u64 = PPQ as u64 / 4;
const STEPS_PER_BAR: u64 = 16;
const KEY: u8 = 60;

/// A generator seeded with a constant: the same noise on every run.
fn noise(state: &mut u32) -> f32 {
    *state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    (*state >> 16) as f32 / 32_768.0 - 1.0
}

fn drum(rate: u32, seconds: f32, mut wave: impl FnMut(f32) -> f32) -> Arc<SampleBuffer> {
    let frames = (rate as f32 * seconds) as usize;
    Arc::new(SampleBuffer {
        sample_rate: rate,
        channels: 1,
        frames,
        data: (0..frames)
            .map(|frame| {
                let t = frame as f32 / rate as f32;
                wave(t) * (-t * 5.0 / seconds).exp()
            })
            .collect(),
    })
}

fn drums(rate: u32, gain: f32) -> RenderSong {
    let tau = std::f32::consts::TAU;
    let kick = drum(rate, 0.25, |t| {
        (tau * (45.0 * t - 2.0 * (-t * 30.0).exp())).sin() * 0.8
    });
    let mut seed = 1;
    let clap = drum(rate, 0.15, move |_| noise(&mut seed) * 0.4);
    let mut seed = 2;
    let hat = drum(rate, 0.05, move |_| noise(&mut seed) * 0.25);

    let length = STEPS_PER_BAR * BARS;
    // Kick on every beat, clap on beats two and four, hat on the off steps.
    let mut notes: Vec<RenderNote> = (0..length)
        .flat_map(|step| {
            let hits = [step % 4 == 0, step % 8 == 4, step % 4 == 2];
            hits.into_iter()
                .enumerate()
                .filter(|(_, hit)| *hit)
                .map(move |(channel, _)| RenderNote {
                    start: Tick(step * STEP),
                    length: Tick(STEP * 2),
                    channel: channel as u32,
                    key: KEY,
                    velocity: 0.8,
                    release: studio_core::DEFAULT_NOTE_RELEASE,
                    pan: 0.0,
                    glide: Default::default(),
                    fine_pitch: 0.0,
                    curve: None,
                })
        })
        .collect();
    notes.sort_by_key(|note| note.start);

    let channel = |sample, mixer_track| RenderChannel {
        sample: Some(sample),
        root_key: KEY,
        volume: 0.8,
        pan: 0.0,
        muted: false,
        pitch: 0.0,
        mixer_track,
        instrument: None,
        voice: Default::default(),
        children: Vec::new(),
    };
    let strip = RenderMixerTrack {
        volume: 1.0,
        pan: 0.0,
        muted: false,
        solo: false,
        route_to: 0,
        effects: Default::default(),
        sends: [None; studio_core::MAX_MIXER_SENDS],
        stereo: studio_core::RenderStereo::NEUTRAL,
    };
    RenderSong {
        tempo: Bpm(120.0),
        time_signature: studio_core::TimeSignature::default(),
        channels: vec![channel(kick, 1), channel(clap, 2), channel(hat, 3)],
        patterns: vec![RenderPattern {
            length: Tick(length * STEP),
            notes,
        }],
        clips: Vec::new(),
        mixer: std::iter::once(RenderMixerTrack {
            volume: gain,
            ..strip
        })
        .chain(std::iter::repeat_n(strip, 3))
        .collect(),
        song_length: Tick::ZERO,
        loop_region: None,
        markers: Vec::new(),
        automation: Vec::new(),
        tempo_map: Default::default(),
        clip_buffers: Vec::new(),
        controllers: Vec::new(),
        curves: Vec::new(),
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    for device in AudioEngine::output_devices()? {
        let mark = if device.is_default { " (default)" } else { "" };
        println!("output device: {}{mark}", device.name);
    }
    let mut args = std::env::args().skip(1);
    let seconds = args.next().map(|a| a.parse()).transpose()?;
    let play_for = Duration::from_secs(seconds.unwrap_or(DEFAULT_SECONDS));
    let mut config = EngineConfig::default();
    if let Some(frames) = args.next() {
        config.buffer_frames = frames.parse()?;
    }
    let gain = args.next().map(|a| a.parse()).transpose()?;
    let (engine, mut handle) = AudioEngine::start(&config)?;
    println!(
        "running at {} Hz, asked for {} frames, alloc-check {}",
        engine.sample_rate(),
        config.buffer_frames,
        cfg!(feature = "alloc-check"),
    );
    handle.send(EngineCommand::SwapSong(Box::new(drums(
        engine.sample_rate(),
        gain.unwrap_or(DEFAULT_GAIN),
    ))))?;
    handle.send(EngineCommand::Play)?;

    let device_error = handle.device_error_flag();
    let started = Instant::now();
    let mut worst_load = 0.0_f32;
    while started.elapsed() < play_for {
        std::thread::sleep(POLL);
        worst_load = worst_load.max(handle.latest_state().cpu_load);
        handle.collect_garbage();
    }
    let state = handle.latest_state();
    println!(
        "playhead {} ticks, master peak {:.3}, cpu load {:.2}% (worst {:.2}%), xruns {}, \
         device error {}",
        state.playhead.0,
        state.meters[0].left,
        state.cpu_load * 100.0,
        worst_load * 100.0,
        state.xruns,
        device_error.load(Ordering::Acquire),
    );
    handle.send(EngineCommand::Stop)?;
    std::thread::sleep(POLL);
    Ok(())
}
