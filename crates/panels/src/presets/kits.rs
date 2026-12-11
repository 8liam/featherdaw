//! Pointing the Loop Slicer at a loop, setting a Drum Pads sample and
//! dumping slices to the piano roll. The editor and the channel rack share
//! these, and each is one undo step.

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use gpui::{App, AppContext as _};
use studio_analysis::slices::{SliceMode, slice_file};
use studio_core::kits::{dump_slices as dump_edits, load_pad_sample, load_slicer_loop};
use studio_core::{ChannelId, Edit, EditError, EditLabel, Project};
use studio_plugin::builtin::SlicerLoop;
use studio_state::{AppState, StateError};

use super::config::{DUMP_SLICES, LOAD_LOOP, LOAD_PAD};

/// Slices the loop on a background thread, then points the slicer on
/// `channel` at it. The engine decodes the file again when it rebuilds the
/// processor, never on the audio thread.
pub(crate) fn load_loop(channel: ChannelId, path: PathBuf, cx: &mut App) {
    let sliced = cx.background_spawn(async move {
        let points = slice_file(&path, SliceMode::Onsets);
        (path, points)
    });
    cx.spawn(async move |cx| {
        let (path, points) = sliced.await;
        cx.update(|cx| {
            let points = match points {
                Ok(points) => points,
                Err(error) => return hint(error.to_string(), cx),
            };
            let layout = SlicerLoop::new(&path, points.sample_rate, points.frames, &points.starts);
            apply_with(LOAD_LOOP, cx, |project| {
                Ok(vec![load_slicer_loop(project, channel, &layout)?])
            });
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
/// pattern, replacing the lane.
pub(crate) fn dump_slices(channel: ChannelId, cx: &mut App) {
    let pattern = AppState::global(cx).workspace.read(cx).current_pattern;
    apply_with(DUMP_SLICES, cx, |project| {
        dump_edits(project, pattern, channel)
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
