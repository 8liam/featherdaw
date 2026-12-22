//! Render cost benchmark: 32 channels, 64 voices, 16 inserts, 256 frames.

use std::error::Error;
use std::sync::Arc;
use std::time::{Duration, Instant};

use criterion::Criterion;
use studio_core::{
    Bpm, EngineCommand, EngineControl, PPQ, RenderChannel, RenderMixerTrack, RenderNote,
    RenderPattern, RenderSong, SampleBuffer, Tick,
};
use studio_engine::config::{DEFAULT_BUFFER_FRAMES, DEFAULT_SAMPLE_RATE, MAX_BLOCK_FRAMES};
use studio_engine::{EngineHandle, Renderer};

const CHANNELS: u32 = 32;
const VOICES_PER_CHANNEL: u8 = 2;
const INSERTS: u16 = 16;
const PATTERN_BARS: u64 = 4;
/// Not the engine rate, so interpolation does real work.
const SOURCE_RATE: u32 = 44_100;
const SOURCE_SECONDS: usize = 10;
const CALLBACKS_FOR_PERCENTILES: usize = 20_000;
const PERCENT: usize = 100;

/// Every voice holds for the whole loop.
fn song() -> RenderSong {
    let frames = SOURCE_RATE as usize * SOURCE_SECONDS;
    let sample = Arc::new(SampleBuffer {
        sample_rate: SOURCE_RATE,
        channels: 2,
        frames,
        data: (0..frames * 2)
            .map(|index| ((index % 211) as f32 / 211.0 - 0.5) * 0.02)
            .collect(),
    });
    let length = Tick(u64::from(PPQ) * 4 * PATTERN_BARS);
    let notes = (0..CHANNELS)
        .flat_map(|channel| {
            (0..VOICES_PER_CHANNEL).map(move |voice| RenderNote {
                start: Tick::ZERO,
                length,
                channel,
                key: 60 - voice,
                velocity: 0.8,
                release: studio_core::DEFAULT_NOTE_RELEASE,
                pan: 0.1,
                glide: Default::default(),
                fine_pitch: 0.0,
                curve: None,
            })
        })
        .collect();
    RenderSong {
        tempo: Bpm(120.0),
        time_signature: studio_core::TimeSignature::default(),
        channels: (0..CHANNELS)
            .map(|index| RenderChannel {
                sample: Some(sample.clone()),
                root_key: 60,
                volume: 0.8,
                pan: -0.2,
                muted: false,
                pitch: 0.0,
                mixer_track: (index % u32::from(INSERTS)) as u16 + 1,
                instrument: None,
                voice: Default::default(),
                children: Vec::new(),
            })
            .collect(),
        patterns: vec![RenderPattern { length, notes }],
        clips: Vec::new(),
        mixer: (0..=INSERTS)
            .map(|_| RenderMixerTrack {
                volume: 0.9,
                pan: 0.1,
                muted: false,
                solo: false,
                route_to: 0,
                effects: Default::default(),
                sends: [None; studio_core::MAX_MIXER_SENDS],
                stereo: studio_core::RenderStereo::NEUTRAL,
            })
            .collect(),
        song_length: Tick::ZERO,
        loop_region: None,
        markers: Vec::new(),
        automation: Vec::new(),
        tempo_map: Default::default(),
        clip_buffers: Vec::new(),
        controllers: Vec::new(),
        performance: Default::default(),
        curves: Vec::new(),
    }
}

fn playing() -> Result<(Renderer, EngineHandle), Box<dyn Error>> {
    let (renderer, mut handle) = Renderer::new(DEFAULT_SAMPLE_RATE, MAX_BLOCK_FRAMES);
    handle.send(EngineCommand::SwapSong(Box::new(song())))?;
    handle.send(EngineCommand::Play)?;
    Ok((renderer, handle))
}

/// Times one callback. Garbage is drained outside the measurement.
fn timed(renderer: &mut Renderer, handle: &mut EngineHandle, block: &mut [f32]) -> Duration {
    let start = Instant::now();
    renderer.render(block);
    let spent = start.elapsed();
    handle.collect_garbage();
    spent
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut block = vec![0.0_f32; DEFAULT_BUFFER_FRAMES as usize * 2];

    let (mut renderer, mut handle) = playing()?;
    let mut criterion = Criterion::default().configure_from_args();
    criterion.bench_function("render_256", |b| {
        b.iter_custom(|iterations| {
            (0..iterations)
                .map(|_| timed(&mut renderer, &mut handle, &mut block))
                .sum()
        })
    });
    criterion.final_summary();

    let (mut renderer, mut handle) = playing()?;
    let mut times: Vec<Duration> = (0..CALLBACKS_FOR_PERCENTILES)
        .map(|_| timed(&mut renderer, &mut handle, &mut block))
        .collect();
    times.sort_unstable();
    let at = |percent: usize| times[(times.len() - 1) * percent / PERCENT];
    let sounding = handle
        .latest_state()
        .channel_activity
        .iter()
        .filter(|level| **level > 0.0)
        .count();
    println!(
        "render_256 over {CALLBACKS_FOR_PERCENTILES} callbacks: p50 {:?}, p99 {:?}, max {:?}; \
         {sounding} channels sounding",
        at(50),
        at(99),
        at(PERCENT),
    );
    Ok(())
}
