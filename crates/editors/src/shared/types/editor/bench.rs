//! Paint timing on the demo song.
//!
//! Run with `cargo test -p studio-editors --release -- --ignored paint_bench --nocapture`.

use std::fmt::Debug;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use gpui::{Entity, TestAppContext, VisualTestContext, px, size};
use studio_core::{
    ChannelField, ChannelKind, Clip, ClipSource, Edit, MinMax, PeakLevel, SampleId, Tick,
    WaveformPeaks,
};
use studio_state::AppState;
use tracing::field::{Field, Visit};
use tracing::{Event, Subscriber};
use tracing_subscriber::layer::{Context, Layer, SubscriberExt as _};

use super::{Editor, Kind};
use crate::shared::actions::Command;

const DEMO_SONG: &str = "../../assets/demo/night-drive.osp";
const PAINT_FIELD: &str = "paint_us";
const ROUNDS: usize = 200;
const ZOOM_OUT_STEPS: usize = 3;
const WINDOW: (f32, f32) = (1920.0, 1080.0);
/// Copies of the song laid end to end for the stress runs.
const TILES: u64 = 40;
/// Audio clips per track.
const AUDIO_CLIPS: u64 = 8;
/// Playlist tracks that get a row of audio clips.
const AUDIO_TRACKS: usize = 6;
/// Length of each audio clip.
const AUDIO_CLIP_TICKS: u64 = 1536;
/// Synthetic waveform: frames, and frames per bin of each peak level.
const AUDIO_FRAMES: usize = 48_000 * 120;
const AUDIO_LEVELS: [u32; 3] = [256, 1024, 4096];

#[derive(Clone, Default)]
struct PaintTimes(Arc<Mutex<Vec<u64>>>);

struct PaintField(Option<u64>);

impl Visit for PaintField {
    fn record_u64(&mut self, field: &Field, value: u64) {
        if field.name() == PAINT_FIELD {
            self.0 = Some(value);
        }
    }

    fn record_debug(&mut self, _: &Field, _: &dyn Debug) {}
}

impl<S: Subscriber> Layer<S> for PaintTimes {
    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        let mut field = PaintField(None);
        event.record(&mut field);
        if let Some(value) = field.0
            && let Ok(mut times) = self.0.lock()
        {
            times.push(value);
        }
    }
}

fn open_demo(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui::init(cx);
        studio_ui::init(cx);
        studio_utils::paths::isolate_config_dir();
        AppState::init_demo(cx);
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(DEMO_SONG);
        let project = AppState::global(cx).project.clone();
        project
            .update(cx, |store, cx| store.open(path, cx))
            .detach();
    });
    cx.run_until_parked();
}

/// Lays `TILES` copies of every clip end to end.
fn tile_playlist(cx: &mut VisualTestContext) {
    cx.update(|_, cx| {
        let project = AppState::global(cx).project.clone();
        project.update(cx, |store, cx| {
            let clips = store.project().playlist.clips.clone();
            let end = clips
                .iter()
                .map(|clip| clip.start.0 + clip.length.0)
                .max()
                .unwrap_or(0);
            let copies = (1..TILES)
                .flat_map(|tile| clips.iter().map(move |clip| (tile, *clip)))
                .map(|(tile, mut clip)| {
                    clip.id = store.allocate_clip_id();
                    clip.start = Tick(clip.start.0 + end * tile);
                    clip
                })
                .collect();
            store.apply(Edit::AddClips { clips: copies }, cx).ok();
        });
    });
    cx.run_until_parked();
}

/// Lays `TILES` copies of every lane's notes end to end in the current pattern.
fn tile_pattern(cx: &mut VisualTestContext) {
    cx.update(|_, cx| {
        let state = AppState::global(cx);
        let pattern = state.workspace.read(cx).current_pattern;
        let project = state.project.clone();
        project.update(cx, |store, cx| {
            let Some(lanes) = store.project().pattern(pattern).map(|p| p.lanes.clone()) else {
                return;
            };
            for lane in lanes {
                let end = lane
                    .notes
                    .iter()
                    .map(|n| n.start.0 + n.length.0)
                    .max()
                    .unwrap_or(0);
                let notes = (1..TILES)
                    .flat_map(|tile| lane.notes.iter().map(move |note| (tile, note.clone())))
                    .map(|(tile, mut note)| {
                        note.id = store.allocate_note_id();
                        note.start = Tick(note.start.0 + end * tile);
                        note
                    })
                    .collect();
                let edit = Edit::AddNotes {
                    pattern,
                    channel: lane.channel,
                    notes,
                };
                store.apply(edit, cx).ok();
            }
        });
    });
    cx.run_until_parked();
}

fn synthetic_peaks() -> WaveformPeaks {
    let levels = AUDIO_LEVELS
        .into_iter()
        .map(|frames_per_bin| PeakLevel {
            frames_per_bin,
            bins: (0..AUDIO_FRAMES.div_ceil(frames_per_bin as usize))
                .map(|bin| {
                    let level = ((bin as f32 * 0.05).sin() * 0.5 + 0.5) * 0.9;
                    let peak = MinMax {
                        min: -level,
                        max: level * 0.8,
                    };
                    [peak, peak]
                })
                .collect(),
        })
        .collect();
    WaveformPeaks {
        frames: AUDIO_FRAMES,
        channels: 2,
        levels,
    }
}

/// Turns the first sampler into an audio clip channel and fills rows of
/// audio clips with a two minute synthetic waveform.
fn add_audio_clips(editor: &Entity<Editor>, cx: &mut VisualTestContext) {
    cx.update(|_, cx| {
        let project = AppState::global(cx).project.clone();
        let sample = project.update(cx, |store, cx| {
            let channel = store
                .project()
                .channels
                .iter()
                .find(|channel| matches!(channel.kind, ChannelKind::Sampler { .. }))?
                .id;
            // No loaded sample has this id, so the synthetic peaks are drawn.
            let sample = SampleId(u64::MAX);
            let kind = Edit::SetChannel {
                id: channel,
                field: ChannelField::Kind(ChannelKind::AudioClip { sample }),
            };
            store.apply(kind, cx).ok()?;
            let tracks: Vec<_> = store
                .project()
                .playlist
                .tracks
                .iter()
                .take(AUDIO_TRACKS)
                .map(|track| track.id)
                .collect();
            let clips = tracks
                .into_iter()
                .flat_map(|track| (0..AUDIO_CLIPS).map(move |tile| (track, tile)))
                .map(|(track, tile)| Clip {
                    id: store.allocate_clip_id(),
                    track,
                    start: Tick(tile * AUDIO_CLIP_TICKS),
                    length: Tick(AUDIO_CLIP_TICKS),
                    source: ClipSource::Audio {
                        channel,
                        offset_frames: 0,
                        audio: Default::default(),
                    },
                    muted: false,
                })
                .collect();
            store.apply(Edit::AddClips { clips }, cx).ok()?;
            Some(sample)
        });
        if let Some(sample) = sample {
            let peaks = Arc::new(synthetic_peaks());
            editor.update(cx, |editor, _| {
                editor.preview_peaks.insert(sample, peaks);
            });
        }
    });
    cx.run_until_parked();
}

fn measure(
    name: &str,
    editor: &Entity<Editor>,
    times: &PaintTimes,
    cx: &mut VisualTestContext,
) -> (usize, u64, u64) {
    cx.simulate_resize(size(px(WINDOW.0), px(WINDOW.1)));
    cx.run_until_parked();
    cx.update(|window, cx| {
        editor.update(cx, |editor, cx| {
            editor.command(Command::ShowAll, window, cx);
            for _ in 0..ZOOM_OUT_STEPS {
                editor.command(Command::Zoom(-1.0), window, cx);
            }
        })
    });
    cx.run_until_parked();
    if let Ok(mut samples) = times.0.lock() {
        samples.clear();
    }
    for _ in 0..ROUNDS {
        cx.update(|_, cx| editor.update(cx, |editor, cx| editor.redraw(cx)));
        cx.run_until_parked();
    }
    let mut samples = times
        .0
        .lock()
        .map(|times| times.clone())
        .unwrap_or_default();
    assert!(
        samples.len() >= ROUNDS,
        "{name}: only {} paints",
        samples.len()
    );
    samples.sort_unstable();
    let median = samples[samples.len() / 2];
    let p95 = samples[samples.len() * 95 / 100];
    let items = cx.update(|_, cx| editor.read(cx).model.items.len());
    println!(
        "{name}: items={items} paints={} median_us={median} p95_us={p95}",
        samples.len()
    );
    (items, median, p95)
}

#[gpui::test]
#[ignore = "timing bench; run in release"]
fn paint_bench_playlist(cx: &mut TestAppContext) {
    let times = PaintTimes::default();
    let _guard =
        tracing::subscriber::set_default(tracing_subscriber::registry().with(times.clone()));
    open_demo(cx);
    let (editor, cx) = cx.add_window_view(|window, cx| Editor::new(Kind::Playlist, window, cx));
    let (items, _, _) = measure("playlist", &editor, &times, cx);
    assert!(items > 0);
    tile_playlist(cx);
    measure("playlist_tiled", &editor, &times, cx);
}

#[gpui::test]
#[ignore = "timing bench; run in release"]
fn paint_bench_playlist_audio(cx: &mut TestAppContext) {
    let times = PaintTimes::default();
    let _guard =
        tracing::subscriber::set_default(tracing_subscriber::registry().with(times.clone()));
    open_demo(cx);
    let (editor, cx) = cx.add_window_view(|window, cx| Editor::new(Kind::Playlist, window, cx));
    add_audio_clips(&editor, cx);
    let (items, _, _) = measure("playlist_audio", &editor, &times, cx);
    assert!(items > 0);
    tile_playlist(cx);
    measure("playlist_audio_tiled", &editor, &times, cx);
}

#[gpui::test]
#[ignore = "timing bench; run in release"]
fn paint_bench_piano_roll(cx: &mut TestAppContext) {
    let times = PaintTimes::default();
    let _guard =
        tracing::subscriber::set_default(tracing_subscriber::registry().with(times.clone()));
    open_demo(cx);
    cx.update(|cx| {
        let state = AppState::global(cx);
        let project = state.project.read(cx).project();
        let busiest = project
            .patterns
            .iter()
            .flat_map(|pattern| pattern.lanes.iter().map(move |lane| (pattern.id, lane)))
            .max_by_key(|(_, lane)| lane.notes.len())
            .map(|(pattern, lane)| (pattern, lane.channel));
        if let Some((pattern, channel)) = busiest {
            state.workspace.clone().update(cx, |workspace, cx| {
                workspace.set_current_pattern(pattern, cx);
                workspace.set_selected_channels(smallvec::smallvec![channel], cx);
            });
        }
    });
    let (editor, cx) = cx.add_window_view(|window, cx| Editor::new(Kind::PianoRoll, window, cx));
    let (items, _, _) = measure("piano_roll", &editor, &times, cx);
    assert!(items > 0);
    tile_pattern(cx);
    measure("piano_roll_tiled", &editor, &times, cx);
}

/// Selected notes dragged in the move timing run.
const DRAG_NOTES: [u64; 2] = [5_000, 20_000];
/// Pointer moves per drag.
const DRAG_MOVES: u32 = 200;

/// Fills the current lane with `count` one-step notes.
fn fill_lane(count: u64, cx: &mut VisualTestContext) {
    cx.update(|_, cx| {
        let state = AppState::global(cx);
        let workspace = state.workspace.read(cx);
        let (pattern, channel) = (workspace.current_pattern, workspace.selected_channels[0]);
        let project = state.project.clone();
        project.update(cx, |store, cx| {
            let notes = (0..count)
                .map(|index| studio_core::Note {
                    id: store.allocate_note_id(),
                    start: Tick(1_000_000 + index * 96),
                    length: Tick(96),
                    key: 40 + (index % 40) as u8,
                    velocity: 0.8,
                    pan: 0.0,
                    muted: false,
                    expr: Default::default(),
                })
                .collect();
            store
                .apply(
                    Edit::AddNotes {
                        pattern,
                        channel,
                        notes,
                    },
                    cx,
                )
                .ok();
        });
    });
    cx.run_until_parked();
}

/// Mean time of one pointer move while every note of the lane is dragged.
fn drag_us(count: u64, cx: &mut TestAppContext) -> (usize, f64) {
    open_demo(cx);
    let (editor, cx) = cx.add_window_view(|window, cx| Editor::new(Kind::PianoRoll, window, cx));
    fill_lane(count, cx);
    cx.simulate_resize(size(px(WINDOW.0), px(WINDOW.1)));
    cx.run_until_parked();
    cx.update(|window, cx| {
        editor.update(cx, |editor, cx| {
            editor.command(Command::SelectAll, window, cx);
            let originals = editor.selected();
            let anchor = originals[0].clone();
            let origin = editor.layout.get().grid().center();
            editor.preview = super::Preview::default();
            editor.gesture = Some(super::Gesture {
                button: gpui::MouseButton::Left,
                origin,
                last: origin,
                mode: crate::shared::types::Mode::Move {
                    anchor,
                    originals,
                    clone: false,
                    new: false,
                },
            });
            let selected = editor.selection.len();
            let start = std::time::Instant::now();
            for step in 0..DRAG_MOVES {
                let offset = px((step % 40) as f32 * 3.0);
                editor.update_gesture(
                    origin + gpui::point(offset, px(0.0)),
                    Default::default(),
                    cx,
                );
            }
            let us = start.elapsed().as_secs_f64() * 1e6 / f64::from(DRAG_MOVES);
            (selected, us)
        })
    })
}

#[gpui::test]
#[ignore = "timing bench; run in release"]
fn drag_bench_small(cx: &mut TestAppContext) {
    let (selected, us) = drag_us(DRAG_NOTES[0], cx);
    println!("drag move: selected={selected} mean_us={us:.1}");
}

#[gpui::test]
#[ignore = "timing bench; run in release"]
fn drag_bench_large(cx: &mut TestAppContext) {
    let (selected, us) = drag_us(DRAG_NOTES[1], cx);
    println!("drag move: selected={selected} mean_us={us:.1}");
}

#[gpui::test]
fn move_drag_hides_every_original_on_every_move(cx: &mut TestAppContext) {
    open_demo(cx);
    let (editor, cx) = cx.add_window_view(|window, cx| Editor::new(Kind::PianoRoll, window, cx));
    fill_lane(10, cx);
    cx.simulate_resize(size(px(WINDOW.0), px(WINDOW.1)));
    cx.run_until_parked();
    cx.update(|window, cx| {
        editor.update(cx, |editor, cx| {
            editor.command(Command::SelectAll, window, cx);
            let originals = editor.selected();
            let ids: crate::shared::selection::Selection =
                originals.iter().map(|item| item.id()).collect();
            let origin = editor.layout.get().grid().center();
            editor.preview = super::Preview::default();
            editor.gesture = Some(super::Gesture {
                button: gpui::MouseButton::Left,
                origin,
                last: origin,
                mode: crate::shared::types::Mode::Move {
                    anchor: originals[0].clone(),
                    originals: originals.clone(),
                    clone: false,
                    new: false,
                },
            });
            for offset in [40.0, 80.0, 20.0] {
                editor.update_gesture(
                    origin + gpui::point(px(offset), px(0.0)),
                    Default::default(),
                    cx,
                );
                assert_eq!(editor.preview.hidden, ids);
                assert_eq!(editor.preview.items.len(), originals.len());
            }
        });
    });
}
