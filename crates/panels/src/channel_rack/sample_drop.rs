//! Load and assign a browser sample in one project edit.

use std::borrow::Cow;
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui::{App, SharedString};
use studio_core::config::DEFAULT_ROOT_KEY;
use studio_core::{
    Channel, ChannelField, ChannelId, ChannelKind, Edit, EditLabel, MixerTrackIndex, ProcessorKey,
    SampleRef,
};
use studio_plugin::builtin::{FILAMENT_ID, PADS_ID, SAMPLER_ID, SLICER_ID};
use studio_state::{AppState, ProjectEvent};

use super::super::config::{ADD_SAMPLE, MIDI_MAX, REPLACE_SAMPLE};
use crate::presets::DROP_ON_PAD;

/// Where [`assign_sample`] puts a sample.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SampleTarget {
    /// Replace what an existing channel plays.
    Channel(ChannelId),
    /// A new sampler channel feeding `mixer_track`, or the master when `None`.
    /// FL routes content dropped on a mixer track to that track.
    NewChannel {
        mixer_track: Option<MixerTrackIndex>,
    },
}

/// A browser sample dropped on a Sampler or Filament instrument sets that instrument's
/// file
/// and keeps its settings. Returns false for any other channel.
pub(crate) fn load_into_sampler(channel: ChannelId, path: &Path, cx: &mut App) -> bool {
    let app = AppState::global(cx);
    let is_sampler = app
        .project
        .read(cx)
        .project()
        .channel(channel)
        .and_then(Channel::processor)
        .is_some_and(|config| matches!(config.processor.as_str(), SAMPLER_ID | FILAMENT_ID));
    if !is_sampler {
        return false;
    }
    if let Err(error) = crate::presets::load_sample(ProcessorKey::Channel(channel), path, cx) {
        let workspace = AppState::global(cx).workspace.clone();
        workspace.update(cx, |state, cx| state.set_hint(error, cx));
    }
    true
}

/// A browser sample dropped on a Loop Slicer channel becomes its loop. On a
/// Drum Pads channel it asks for a pad instead of replacing the kit. Returns
/// false for any other channel.
pub(crate) fn load_into_kit(channel: ChannelId, path: &Path, cx: &mut App) -> bool {
    let app = AppState::global(cx);
    let processor = app
        .project
        .read(cx)
        .project()
        .channel(channel)
        .and_then(Channel::processor)
        .map(|config| config.processor.as_str().to_owned());
    match processor.as_deref() {
        Some(SLICER_ID) => crate::presets::load_loop(channel, path.to_path_buf(), cx),
        Some(PADS_ID) => {
            let workspace = AppState::global(cx).workspace.clone();
            workspace.update(cx, |state, cx| state.set_hint(DROP_ON_PAD.to_owned(), cx));
        }
        _ => return false,
    }
    true
}

pub(crate) fn assign_sample(target: SampleTarget, path: PathBuf, name: SharedString, cx: &mut App) {
    // As in FL, a channel is named after its sample, without the extension.
    let name = path
        .file_stem()
        .map_or(name, |stem| stem.to_string_lossy().into_owned().into());
    let app = AppState::global(cx);
    let samples = app.samples.clone();
    let project = app.project.clone();
    let workspace = app.workspace.clone();
    let loaded = samples.update(cx, |store, cx| store.load(path.clone(), cx));
    let stale = Rc::new(Cell::new(false));
    let replaced = stale.clone();
    let subscription = cx.subscribe(&project, move |_, event: &ProjectEvent, _| {
        if *event == ProjectEvent::Loaded {
            replaced.set(true);
        }
    });
    cx.spawn(async move |cx| {
        let result = loaded.await;
        if stale.get() {
            return;
        }
        drop(subscription);
        cx.update(|cx| {
            let result = result.and_then(|id| {
                project.update(cx, |store, cx| {
                    let song = store.project();
                    let mut edits = Vec::with_capacity(3);
                    if song.sample(id).is_none() {
                        edits.push(Edit::AddSample {
                            sample: SampleRef {
                                id,
                                path,
                                relative_path: None,
                            },
                        });
                    }
                    if let SampleTarget::Channel(channel) = target {
                        let Some(target) = song.channel(channel) else {
                            return Ok(None);
                        };
                        let kind = match target.kind {
                            ChannelKind::Sampler { root_key, .. } => ChannelKind::Sampler {
                                sample: Some(id),
                                root_key: root_key.min(MIDI_MAX),
                            },
                            ChannelKind::AudioClip { .. } => ChannelKind::AudioClip { sample: id },
                            // As in FL, a sample dropped on a plugin or layer channel replaces it.
                            ChannelKind::Instrument { .. } | ChannelKind::Layer { .. } => {
                                ChannelKind::Sampler {
                                    sample: Some(id),
                                    root_key: DEFAULT_ROOT_KEY,
                                }
                            }
                        };
                        if target.kind == kind && edits.is_empty() {
                            return Ok(None);
                        }
                        if target.name != name.as_ref() {
                            edits.push(Edit::SetChannel {
                                id: channel,
                                field: ChannelField::Name(name.to_string()),
                            });
                        }
                        edits.push(Edit::SetChannel {
                            id: channel,
                            field: ChannelField::Kind(kind),
                        });
                        store.apply(
                            Edit::Batch {
                                label: EditLabel(Cow::Borrowed(REPLACE_SAMPLE)),
                                edits,
                            },
                            cx,
                        )?;
                        Ok(None)
                    } else {
                        let index = song.channels.len();
                        let channel_id = store.allocate_channel_id();
                        let mut channel = Channel::sampler(channel_id, name.to_string());
                        if let SampleTarget::NewChannel {
                            mixer_track: Some(track),
                        } = target
                        {
                            channel.mixer_track = track;
                        }
                        channel.kind = ChannelKind::Sampler {
                            sample: Some(id),
                            root_key: DEFAULT_ROOT_KEY,
                        };
                        edits.push(Edit::AddChannel { channel, index });
                        store.apply(
                            Edit::Batch {
                                label: EditLabel(Cow::Borrowed(ADD_SAMPLE)),
                                edits,
                            },
                            cx,
                        )?;
                        Ok(Some(channel_id))
                    }
                })
            });
            workspace.update(cx, |state, cx| match result {
                Ok(Some(id)) => state.set_selected_channels([id].into_iter().collect(), cx),
                Ok(None) => {}
                Err(error) => state.set_hint(error.to_string(), cx),
            });
        });
    })
    .detach();
}
