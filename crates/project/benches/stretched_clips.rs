//! Song compile benchmark on projects full of stretched loops.
//!
//! Run with `cargo bench -p studio-project --bench stretched_clips`. Each
//! project has a number of 4-bar stereo loops, every one recorded at its own
//! tempo and fitted to the song's, each used in several playlist clips.
//! Prints how long the first compile takes, then the median compile after a
//! small edit that touches no audio, such as a fader move. The bridge runs
//! that compile on the UI thread after every edit.

#![allow(clippy::expect_used, reason = "bench")]

use std::sync::Arc;
use std::time::{Duration, Instant};

use studio_core::{
    AudioClipParams, Bpm, Channel, ChannelField, ChannelKind, Clip, ClipStretch, Edit, Project,
    RenderSong, SampleBuffer, SamplePool, SampleRef, Tick, apply,
};
use studio_project::{ProcessorSlots, compile_song, pending_stretches};

const RATE: u32 = 48_000;
const SONG_BPM: f64 = 128.0;
const FIRST_LOOP_BPM: f64 = 88.0;
const LOOP_BEATS: f64 = 16.0;
const LOOP_TICKS: u64 = 16 * 96;
const REPEATS: u64 = 4;
const TRACKS: u64 = 16;
const EDITS: usize = 7;
const LOOP_COUNTS: [usize; 5] = [8, 32, 33, 48, 64];

fn noise(seed: u32, frames: usize) -> SampleBuffer {
    let mut value = seed | 1;
    let data: Vec<f32> = (0..frames * 2)
        .map(|_| {
            // xorshift: cheap, and no two loops alike.
            value ^= value << 13;
            value ^= value >> 17;
            value ^= value << 5;
            (value >> 16) as f32 / 65_536.0 - 0.5
        })
        .collect();
    SampleBuffer {
        sample_rate: RATE,
        channels: 2,
        frames,
        data: data.into_boxed_slice(),
    }
}

/// `loops` audio channels, each on its own sample and with its own clips.
fn project(loops: usize) -> (Project, SamplePool) {
    let mut project = Project::new_default();
    project.tempo = Bpm(SONG_BPM);
    let mut pool = SamplePool::new();
    let tracks: Vec<_> = project
        .playlist
        .tracks
        .iter()
        .map(|track| track.id)
        .collect();
    for index in 0..loops {
        let bpm = FIRST_LOOP_BPM + index as f64 / 2.0;
        let frames = (LOOP_BEATS * 60.0 / bpm * f64::from(RATE)) as usize;
        let sample = project.allocate_sample_id();
        project.samples.push(SampleRef {
            id: sample,
            path: format!("/loops/{index}.wav").into(),
            relative_path: None,
        });
        pool.insert(sample, Arc::new(noise(index as u32 + 1, frames)));
        let id = project.allocate_channel_id();
        let mut channel = Channel::sampler(id, format!("Loop {index}"));
        channel.kind = ChannelKind::AudioClip { sample };
        project.channels.push(channel);
        let audio = AudioClipParams {
            stretch: ClipStretch::Tempo {
                source_bpm_milli: (bpm * 1000.0) as u32,
            },
            ..AudioClipParams::default()
        };
        for repeat in 0..REPEATS {
            let clip = project.allocate_clip_id();
            let slot = index as u64 / TRACKS * REPEATS + repeat;
            project.playlist.clips.push(Clip {
                id: clip,
                track: tracks[index % tracks.len()],
                start: Tick(slot * LOOP_TICKS),
                length: Tick(LOOP_TICKS),
                source: studio_core::ClipSource::Audio {
                    channel: id,
                    offset_frames: 0,
                    audio,
                },
                muted: false,
            });
        }
    }
    project
        .playlist
        .clips
        .sort_by_key(|clip| (clip.start, clip.id));
    (project, pool)
}

fn millis(time: Duration) -> f64 {
    time.as_secs_f64() * 1_000.0
}

fn main() {
    let slots = ProcessorSlots::default();
    println!("loops | first compile ms | compile after an edit ms (median, min, max)");
    for loops in LOOP_COUNTS {
        let (mut project, pool) = project(loops);
        // The bridge does this off the UI thread when it has anything to do.
        let start = Instant::now();
        let stretched: Vec<_> = pending_stretches(&project, &pool)
            .into_iter()
            .map(studio_project::PendingStretch::run)
            .collect();
        // As in the app, the engine plays one song until the next replaces it.
        let mut playing: RenderSong = compile_song(&project, &pool, &slots);
        let first = start.elapsed();
        drop(stretched);
        assert_eq!(playing.clip_buffers.len(), loops);
        let channel = project.channels.last().expect("channel").id;
        let mut times: Vec<Duration> = (0..EDITS)
            .map(|edit| {
                let field = ChannelField::Volume(0.5 + edit as f32 / 100.0);
                apply(&mut project, Edit::SetChannel { id: channel, field }).expect("edit");
                let start = Instant::now();
                let _ = std::hint::black_box(pending_stretches(&project, &pool));
                let next = compile_song(&project, &pool, &slots);
                let time = start.elapsed();
                assert_eq!(next.clip_buffers, playing.clip_buffers);
                playing = next;
                time
            })
            .collect();
        times.sort_unstable();
        println!(
            "{loops:>5} | {:>16.1} | {:>10.3} {:>10.3} {:>10.3}",
            millis(first),
            millis(times[times.len() / 2]),
            millis(times[0]),
            millis(times[times.len() - 1]),
        );
    }
}
