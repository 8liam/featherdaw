//! Synthetic arrangement, notes and waveform used by the demo windows.

use std::{borrow::Cow, path::PathBuf, sync::Arc};

use gpui::App;
use studio_core::{
    Channel, ChannelKind, Clip, ClipSource, Edit, EditLabel, MinMax, Note, PeakLevel,
    PlaylistTrack, SampleId, SampleRef, Tick, TrackHeight, WaveformPeaks,
};
use studio_state::{AppState, ProjectStore};

use super::Demo;

const STRESS_NOTES: usize = 10_000;
const STRESS_CLIPS: usize = 2_000;
const STRESS_TRACKS: usize = 200;
const REGULAR_NOTES: usize = 21;
const REGULAR_CLIPS: usize = 14;
const BAR: u64 = 384;
const SEED: &str = "Seed editor demo";
const SAMPLE_PATH: &str = "featherdaw-demo-waveform.wav";
const SAMPLE_NAME: &str = "Synthesized waveform";
const SAMPLE_FRAMES: usize = 96_000;
const BIN_WIDTHS: [u32; 4] = [16, 64, 256, 1024];

pub(super) fn seed(demo: Demo, stress: bool, cx: &mut App) {
    let project = AppState::global(cx).project.clone();
    project.update(cx, |store, cx| {
        let mut edits = seed_notes(matches!(demo, Demo::PianoRoll) && stress, store);
        if matches!(demo, Demo::Playlist) {
            edits.extend(seed_clips(stress, store));
        }
        let batch = Edit::Batch {
            label: EditLabel(Cow::Borrowed(SEED)),
            edits,
        };
        if let Err(error) = store.apply(batch, cx) {
            tracing::error!(%error, "demo content failed");
        }
    });
}

fn seed_notes(stress: bool, store: &mut ProjectStore) -> Vec<Edit> {
    let Some(channel) = store.project().channels.first().map(|channel| channel.id) else {
        return Vec::new();
    };
    let Some(pattern) = store.project().patterns.first().map(|pattern| pattern.id) else {
        return Vec::new();
    };
    let count = if stress { STRESS_NOTES } else { REGULAR_NOTES };
    let notes = (0..count)
        .map(|index| {
            let (start, key, length) = if stress {
                let column = (index / 32) as u64;
                (
                    column * 12,
                    47 + (index * 11 % 32) as u8,
                    8 + index as u64 % 8,
                )
            } else {
                let scale = [0, 4, 7, 2, 5, 9, 12];
                (
                    index as u64 * 36,
                    60 + scale[index % scale.len()],
                    24 + index as u64 % 3 * 12,
                )
            };
            Note {
                id: store.allocate_note_id(),
                start: Tick(start),
                length: Tick(length),
                key,
                velocity: 0.45 + (index % 10) as f32 * 0.05,
                pan: 0.0,
                muted: false,
                expr: Default::default(),
            }
        })
        .collect();
    vec![Edit::AddNotes {
        pattern,
        channel,
        notes,
    }]
}

fn seed_clips(stress: bool, store: &mut ProjectStore) -> Vec<Edit> {
    let Some(pattern) = store.project().patterns.first().map(|pattern| pattern.id) else {
        return Vec::new();
    };
    let mut tracks: Vec<_> = store
        .project()
        .playlist
        .tracks
        .iter()
        .map(|track| track.id)
        .collect();
    let mut edits = Vec::new();
    if stress {
        for index in tracks.len()..STRESS_TRACKS {
            let id = store.allocate_playlist_track_id();
            tracks.push(id);
            let mut track = PlaylistTrack::numbered(id, index + 1);
            track.height = match index % 7 {
                0 => TrackHeight::Large,
                1 => TrackHeight::Small,
                _ => TrackHeight::Normal,
            };
            edits.push(Edit::AddPlaylistTrack { track, index });
        }
    }
    let sample = store.allocate_sample_id();
    let channel = store.allocate_channel_id();
    let path = std::env::temp_dir().join(SAMPLE_PATH);
    edits.push(Edit::AddSample {
        sample: SampleRef {
            id: sample,
            path,
            relative_path: Some(PathBuf::from(SAMPLE_PATH)),
        },
    });
    let mut audio = Channel::sampler(channel, SAMPLE_NAME);
    audio.kind = ChannelKind::AudioClip { sample };
    edits.push(Edit::AddChannel {
        channel: audio,
        index: store.project().channels.len(),
    });
    let count = if stress { STRESS_CLIPS } else { REGULAR_CLIPS };
    let clips = (0..count)
        .map(|index| {
            let audio = index % 8 == 2;
            let (row, start) = if stress {
                (
                    index % tracks.len(),
                    (index / tracks.len()) as u64 * BAR + (index % 3) as u64 * 24,
                )
            } else {
                (
                    index % 5,
                    (index / 5) as u64 * BAR * 2 + (index % 3) as u64 * 96,
                )
            };
            Clip {
                id: store.allocate_clip_id(),
                track: tracks[row],
                start: Tick(start),
                length: Tick(if audio { BAR } else { BAR * 2 }),
                source: if audio {
                    ClipSource::Audio {
                        channel,
                        offset_frames: 0,
                        audio: Default::default(),
                    }
                } else {
                    ClipSource::Pattern {
                        pattern,
                        offset: Tick::ZERO,
                    }
                },
                muted: false,
            }
        })
        .collect();
    edits.push(Edit::AddClips { clips });
    edits
}

pub(super) fn waveform(cx: &App) -> (SampleId, Arc<WaveformPeaks>) {
    let sample = AppState::global(cx)
        .project
        .read(cx)
        .project()
        .samples
        .last()
        .map_or(SampleId(0), |sample| sample.id);
    let levels = BIN_WIDTHS
        .into_iter()
        .map(|frames_per_bin| {
            let bins = (0..SAMPLE_FRAMES.div_ceil(frames_per_bin as usize))
                .map(|index| {
                    let frame = index as f32 * frames_per_bin as f32;
                    let phase = frame / SAMPLE_FRAMES as f32;
                    let envelope =
                        (phase * std::f32::consts::TAU * 5.0).sin().abs() * (1.0 - phase) * 0.85
                            + 0.07;
                    [
                        MinMax {
                            min: -envelope,
                            max: envelope,
                        },
                        MinMax {
                            min: -envelope * 0.72,
                            max: envelope * 0.72,
                        },
                    ]
                })
                .collect();
            PeakLevel {
                frames_per_bin,
                bins,
            }
        })
        .collect();
    (
        sample,
        Arc::new(WaveformPeaks {
            frames: SAMPLE_FRAMES,
            channels: 2,
            levels,
        }),
    )
}
