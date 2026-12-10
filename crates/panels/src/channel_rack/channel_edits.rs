//! Channel creation, selection, ordering and routing.

use gpui::Context;
use studio_core::config::{MAX_CHANNELS, MAX_MIXER_TRACKS};
use studio_core::{
    Channel, ChannelField, ChannelId, ChannelKind, Edit, EditError, MixerTrackIndex,
};
use studio_plugin::{ProcessorConfig, ProcessorId};
use studio_state::AppState;

use super::super::config::*;
use super::super::types::{
    ChannelRack, Solo, apply, batch, clamp_note, edit_project, hint, pan, root_key, select, volume,
};

impl ChannelRack {
    pub(in crate::channel_rack) fn add_channel(&mut self, cx: &mut Context<Self>) {
        self.add_with(
            |id, index| Channel::sampler(id, format!("{CHANNEL_PREFIX} {}", index + 1)),
            cx,
        );
    }

    /// Adds a channel played by the registered instrument `processor`.
    pub(super) fn add_instrument(
        &mut self,
        processor: ProcessorId,
        name: &str,
        cx: &mut Context<Self>,
    ) {
        self.add_with(
            |id, index| {
                let name = format!("{name} {}", index + 1);
                Channel::instrument(id, name, ProcessorConfig::new(processor))
            },
            cx,
        );
    }

    fn add_with(
        &mut self,
        channel: impl FnOnce(ChannelId, usize) -> Channel,
        cx: &mut Context<Self>,
    ) {
        let mut added = None;
        let success = edit_project(cx, |store, cx| {
            let index = store.project().channels.len();
            let id = store.allocate_channel_id();
            store.apply(
                Edit::AddChannel {
                    channel: channel(id, index),
                    index,
                },
                cx,
            )?;
            added = Some(id);
            Ok(())
        });
        if success && let Some(id) = added {
            select([id].into_iter().collect(), cx);
        }
    }

    pub(super) fn mute_index(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(id) = AppState::global(cx)
            .project
            .read(cx)
            .project()
            .channels
            .get(index)
            .map(|channel| channel.id)
        {
            self.mute_channel(id, cx);
        }
    }

    pub(in crate::channel_rack) fn mute_channel(&mut self, id: ChannelId, cx: &mut Context<Self>) {
        let project = AppState::global(cx).project.read(cx).project();
        if let Some(channel) = project.channel(id) {
            let new = !channel.muted;
            if apply(
                Edit::SetChannel {
                    id,
                    field: ChannelField::Muted(new),
                },
                cx,
            ) {
                self.solo = None;
            }
        }
    }

    pub(in crate::channel_rack) fn solo_index(&mut self, index: usize, cx: &mut Context<Self>) {
        let project = AppState::global(cx).project.read(cx).project();
        let Some(target) = project.channels.get(index).map(|channel| channel.id) else {
            return;
        };
        let active = self.solo.as_ref().filter(|solo| {
            project
                .channels
                .iter()
                .all(|channel| channel.muted == (channel.id != solo.channel))
        });
        let restoring = active.is_some_and(|solo| solo.channel == target);
        let saved_mutes = active.map_or_else(
            || {
                project
                    .channels
                    .iter()
                    .map(|channel| (channel.id, channel.muted))
                    .collect()
            },
            |solo| solo.mutes.clone(),
        );
        let edits = project
            .channels
            .iter()
            .filter_map(|channel| {
                let muted = if restoring {
                    saved_mutes
                        .iter()
                        .find(|(id, _)| *id == channel.id)
                        .map_or(channel.muted, |(_, mute)| *mute)
                } else {
                    channel.id != target
                };
                (muted != channel.muted).then_some(Edit::SetChannel {
                    id: channel.id,
                    field: ChannelField::Muted(muted),
                })
            })
            .collect::<Vec<_>>();
        let label = if restoring {
            RESTORE_MUTES
        } else {
            SOLO_CHANNEL
        };
        if edits.is_empty() || apply(batch(label, edits), cx) {
            self.solo = (!restoring).then_some(Solo {
                channel: target,
                mutes: saved_mutes,
            });
        }
    }

    pub(super) fn select_adjacent(&mut self, delta: isize, cx: &mut Context<Self>) {
        let project = AppState::global(cx).project.read(cx).project();
        let index = self
            .selection
            .1
            .first()
            .and_then(|id| project.channel_index(*id))
            .map_or_else(
                || {
                    if delta < 0 {
                        project.channels.len().saturating_sub(1)
                    } else {
                        0
                    }
                },
                |index| {
                    index
                        .saturating_add_signed(delta)
                        .min(project.channels.len().saturating_sub(1))
                },
            );
        if let Some(channel) = project.channels.get(index)
            && self.selection.1.as_slice() != [channel.id]
        {
            select([channel.id].into_iter().collect(), cx);
        }
    }

    pub(super) fn move_channels(&mut self, delta: isize, cx: &mut Context<Self>) {
        let mut order = AppState::global(cx)
            .project
            .read(cx)
            .project()
            .channels
            .iter()
            .map(|channel| channel.id)
            .collect::<Vec<_>>();
        let selected = &self.selection.1;
        let mut edits = Vec::new();
        if delta < 0 {
            for index in 1..order.len() {
                if selected.contains(&order[index]) && !selected.contains(&order[index - 1]) {
                    edits.push(Edit::MoveChannel {
                        id: order[index],
                        to: index - 1,
                    });
                    order.swap(index, index - 1);
                }
            }
        } else {
            for index in (1..order.len()).rev() {
                if selected.contains(&order[index - 1]) && !selected.contains(&order[index]) {
                    edits.push(Edit::MoveChannel {
                        id: order[index - 1],
                        to: index,
                    });
                    order.swap(index, index - 1);
                }
            }
        }
        if !edits.is_empty() {
            apply(batch(MOVE_CHANNELS, edits), cx);
        }
    }

    pub(super) fn clone_channels(&mut self, cx: &mut Context<Self>) {
        let selected = &self.selection.1;
        let mut cloned = studio_state::ChannelSelection::new();
        if selected.is_empty() {
            return;
        }
        let success = edit_project(cx, |store, cx| {
            let project = store.project();
            let sources = project
                .channels
                .iter()
                .enumerate()
                .filter(|(_, channel)| selected.contains(&channel.id))
                .map(|(index, channel)| {
                    let notes = project
                        .patterns
                        .iter()
                        .filter_map(|pattern| {
                            pattern
                                .lane(channel.id)
                                .map(|lane| (pattern.id, lane.notes.clone()))
                        })
                        .collect::<Vec<_>>();
                    (index, channel.clone(), notes)
                })
                .collect::<Vec<_>>();
            if project.channels.len() + sources.len() > MAX_CHANNELS {
                return Err(EditError::LimitReached.into());
            }

            let mut edits = Vec::new();
            for (offset, (index, mut channel, lanes)) in sources.into_iter().enumerate() {
                let id = store.allocate_channel_id();
                cloned.push(id);
                channel.id = id;
                channel.name.push_str(CLONE_SUFFIX);
                channel.volume = volume(channel.volume);
                channel.pan = pan(channel.pan);
                if let ChannelKind::Sampler { sample, .. } = channel.kind {
                    channel.kind = ChannelKind::Sampler {
                        sample,
                        root_key: root_key(&channel.kind),
                    };
                }
                edits.push(Edit::AddChannel {
                    channel,
                    index: index + offset + 1,
                });
                for (pattern, mut notes) in lanes {
                    for note in &mut notes {
                        note.id = store.allocate_note_id();
                        clamp_note(note);
                    }
                    edits.push(Edit::AddNotes {
                        pattern,
                        channel: id,
                        notes,
                    });
                }
            }
            if !edits.is_empty() {
                store.apply(batch(CLONE_CHANNELS, edits), cx)?;
            }
            Ok(())
        });
        if success && !cloned.is_empty() {
            select(cloned, cx);
        }
    }

    pub(super) fn delete_channels(&mut self, cx: &mut Context<Self>) {
        let project = AppState::global(cx).project.read(cx).project();
        let selected = &self.selection.1;
        let mut first = None;
        let edits = project
            .channels
            .iter()
            .enumerate()
            .filter(|(_, channel)| selected.contains(&channel.id))
            .map(|(index, channel)| {
                first.get_or_insert(index);
                Edit::RemoveChannel { id: channel.id }
            })
            .collect::<Vec<_>>();
        let Some(first) = first else { return };
        let replacement = project
            .channels
            .iter()
            .skip(first)
            .find(|channel| !selected.contains(&channel.id))
            .or_else(|| project.channels[..first].last())
            .map(|channel| channel.id);
        if apply(batch(DELETE_CHANNELS, edits), cx) {
            self.gesture = None;
            self.rename = None;
            self.solo = None;
            select(replacement.into_iter().collect(), cx);
        }
    }

    pub(super) fn route_channels(&mut self, cx: &mut Context<Self>) {
        let project = AppState::global(cx).project.read(cx).project();
        let channels = project
            .channels
            .iter()
            .filter(|channel| self.selection.1.contains(&channel.id))
            .map(|channel| channel.id)
            .collect::<Vec<_>>();
        if channels.is_empty() {
            return;
        }
        let mut used = [false; MAX_MIXER_TRACKS];
        for channel in &project.channels {
            if let Some(slot) = used.get_mut(usize::from(channel.mixer_track.0)) {
                *slot = true;
            }
        }
        let free = (1..project.mixer.tracks.len().min(MAX_MIXER_TRACKS))
            .filter(|&index| !used[index])
            .take(channels.len())
            .collect::<Vec<_>>();
        if free.len() < channels.len() {
            hint(NO_FREE_MIXER_TRACKS, cx);
            return;
        }
        let edits = channels
            .into_iter()
            .zip(free)
            .map(|(id, track)| Edit::SetChannel {
                id,
                field: ChannelField::MixerTrack(MixerTrackIndex(track as u16)),
            })
            .collect();
        apply(batch(ROUTE_CHANNELS, edits), cx);
    }
}
