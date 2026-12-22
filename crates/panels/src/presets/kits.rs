//! Pointing the Loop Slicer at a loop and cutting it, setting a Drum Pads sample and
//! dumping slices to the piano roll. The editor and the channel rack share
//! these, and each is one undo step.

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use gpui::{App, AppContext as _};
use studio_analysis::slices::{OnsetSlicing, SliceMode, SlicePoints, slice_file};
use studio_core::kits::{
    dump_slices as dump_edits, load_pad_sample, load_slicer_loop, set_slice_starts,
};
use studio_core::{ChannelId, Edit, EditError, EditLabel, Project};
use studio_plugin::builtin::{SLICER_ID, SlicerLoop};
use studio_state::{AppState, StateError};

use super::config::{
    DUMP_SLICES, EDIT_MARKERS, LOAD_LOOP, LOAD_PAD, MISSING_LOOP, NO_TRACK, PLACE_SLICE, SLICE_LOOP,
};

/// Slices the loop on a background thread, then points the slicer on
/// `channel` at it. The engine decodes the file again when it rebuilds the
/// processor, never on the audio thread.
pub(crate) fn load_loop(channel: ChannelId, path: PathBuf, cx: &mut App) {
    slice(
        path,
        SliceMode::Onsets(OnsetSlicing::default()),
        cx,
        move |path, points, cx| {
            let layout = SlicerLoop::new(path, points.sample_rate, points.frames, &points.starts);
            apply_with(LOAD_LOOP, cx, |project| {
                Ok(vec![load_slicer_loop(project, channel, &layout)?])
            });
        },
    );
}

/// Cuts the loop already on `channel` again, on a background thread. Does
/// nothing if the slicer plays another loop by the time that is done.
pub(crate) fn cut_loop(channel: ChannelId, mode: SliceMode, cx: &mut App) {
    let Some(before) = loaded(channel, cx) else {
        return hint(EditError::NoSlices(channel).to_string(), cx);
    };
    let Some(path) = before.file() else {
        return hint(MISSING_LOOP.to_owned(), cx);
    };
    slice(path, mode, cx, move |_, points, cx| {
        if loaded(channel, cx).is_none_or(|now| now.path != before.path) {
            return;
        }
        // The file may have changed since it was loaded, so its length and
        // rate come from this decode.
        let file = SlicerLoop {
            sample_rate: points.sample_rate,
            frames: points.frames,
            ..before
        };
        // Syllables leave out the pauses; other cuts run into each other.
        let layout = if points.ends.is_empty() {
            file.with_starts(&points.starts)
        } else {
            let spans: Vec<_> = points
                .spans()
                .iter()
                .map(|span| (span.start, span.end))
                .collect();
            file.with_spans(&spans)
        };
        apply_with(SLICE_LOOP, cx, |project| {
            Ok(vec![load_slicer_loop(project, channel, &layout)?])
        });
    });
}

/// Moves the slice markers of the slicer on `channel` to `starts`, keeping
/// each slice's settings with its audio.
pub(crate) fn set_markers(channel: ChannelId, starts: &[u64], cx: &mut App) {
    apply_with(EDIT_MARKERS, cx, |project| {
        Ok(vec![set_slice_starts(project, channel, starts)?])
    });
}

/// Places slice `index` at the playhead as an audio clip on the first free
/// playlist track.
pub(crate) fn place_slice(channel: ChannelId, index: usize, cx: &mut App) {
    let Some(layout) = loaded(channel, cx) else {
        return hint(EditError::NoSlices(channel).to_string(), cx);
    };
    let (Some(first), Some(path)) = (layout.starts.get(index).copied(), layout.file()) else {
        return hint(MISSING_LOOP.to_owned(), cx);
    };
    let end = layout.slice_end(index);
    let samples = AppState::global(cx).samples.clone();
    let task = samples.update(cx, |store, cx| store.load(path.clone(), cx));
    cx.spawn(async move |cx| {
        let result = task.await;
        cx.update(|cx| {
            let app = AppState::global(cx);
            let buffer = match result {
                Ok(sample) => app.samples.read(cx).buffer(sample),
                Err(error) => return hint(error.to_string(), cx),
            };
            let Some(buffer) = buffer else {
                return hint(MISSING_LOOP.to_owned(), cx);
            };
            // Clips count frames at the rate the pool holds.
            let scale = buffer.frames as f64 / layout.frames as f64;
            let frame = |at: u64| (at as f64 * scale).round() as usize;
            let start = app.engine.read(cx).state().playhead;
            let project = app.project.clone();
            let placed = project.update(cx, |store, cx| {
                let part = frame(first)..frame(end);
                store.place_audio_part(&path, part, buffer.sample_rate, start, PLACE_SLICE, cx)
            });
            if placed.is_none() {
                hint(NO_TRACK.to_owned(), cx);
            }
        });
    })
    .detach();
}

/// The loop on the slicer of `channel`.
fn loaded(channel: ChannelId, cx: &App) -> Option<SlicerLoop> {
    let project = AppState::global(cx).project.read(cx).project();
    let config = project.channel(channel)?.processor()?;
    (config.processor.as_str() == SLICER_ID)
        .then(|| SlicerLoop::from_blob(&config.state.blob))
        .flatten()
}

/// Decodes and slices `path` on a background thread, then runs `done`.
fn slice(
    path: PathBuf,
    mode: SliceMode,
    cx: &mut App,
    done: impl FnOnce(&Path, SlicePoints, &mut App) + 'static,
) {
    let sliced = cx.background_spawn(async move {
        let points = slice_file(&path, mode);
        (path, points)
    });
    cx.spawn(async move |cx| {
        let (path, points) = sliced.await;
        cx.update(|cx| match points {
            Ok(points) => done(&path, points, cx),
            Err(error) => hint(error.to_string(), cx),
        });
    })
    .detach();
}

/// Replaces every layer of one Drum Pads pad with `path`.
pub(crate) fn load_pad(channel: ChannelId, pad: usize, path: &Path, cx: &mut App) {
    apply_with(LOAD_PAD, cx, |project| {
        Ok(vec![load_pad_sample(project, channel, pad, None, path)?])
    });
}

/// Writes one note per slice of the slicer on `channel` into the current
/// pattern, replacing the lane. `shuffle` seeds a random slice order.
pub(crate) fn dump_slices(channel: ChannelId, shuffle: Option<u64>, cx: &mut App) {
    let pattern = AppState::global(cx).workspace.read(cx).current_pattern;
    apply_with(DUMP_SLICES, cx, |project| {
        dump_edits(project, pattern, channel, shuffle)
    });
}

/// Plans edits against the project and applies them as one undo step.
fn apply_with(
    label: &'static str,
    cx: &mut App,
    plan: impl FnOnce(&mut Project) -> Result<Vec<Edit>, EditError>,
) {
    let project = AppState::global(cx).project.clone();
    let result = project.update(cx, |store, cx| -> Result<(), StateError> {
        let edits = store.plan_with(plan)?;
        store.apply(
            Edit::Batch {
                label: EditLabel(Cow::Borrowed(label)),
                edits,
            },
            cx,
        )?;
        Ok(())
    });
    if let Err(error) = result {
        hint(error.to_string(), cx);
    }
}

fn hint(message: String, cx: &mut App) {
    let workspace = AppState::global(cx).workspace.clone();
    workspace.update(cx, |state, cx| state.set_hint(message, cx));
}
