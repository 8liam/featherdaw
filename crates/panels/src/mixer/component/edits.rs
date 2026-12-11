//! Mixer actions and structural edits.

use std::borrow::Cow;

use gpui::component::input::InputState;
use gpui::{App, Context, Entity, Window};
use studio_core::{
    ChannelField, Edit, EditLabel, MixerSend, MixerTrackField as Field, MixerTrackIndex, Project,
};
use studio_state::{AppState, ProjectStore};

use crate::mixer::{
    config::{LINK_LABEL, MOVE_LABEL, UNMUTE_ALL_LABEL},
    types::Mixer,
};

impl Mixer {
    /// Turns the selected track's name into a text field.
    pub(in crate::mixer) fn rename(&self, window: &mut Window, cx: &mut Context<Self>) {
        // The docked "C" strip always shows the selected track.
        self.current_strip
            .update(cx, |strip, cx| strip.start_rename(window, cx));
    }

    pub(in crate::mixer) fn toggle_solo(&self, cx: &mut Context<Self>) {
        let project = AppState::global(cx).project.clone();
        let index = self.selected;
        if let Some(track) = project.read(cx).project().mixer_track(index) {
            let solo = !track.solo;
            apply_edit(
                Edit::SetMixerTrack {
                    index,
                    field: Field::Solo(solo),
                },
                cx,
            );
        }
    }

    pub(in crate::mixer) fn link_channels(&self, cx: &mut Context<Self>) {
        let app = AppState::global(cx);
        let workspace = app.workspace.read(cx);
        let project = app.project.read(cx).project();
        let index = self.selected;
        let edits = workspace
            .selected_channels
            .iter()
            .filter_map(|id| {
                let channel = project.channel(*id)?;
                (channel.mixer_track != index).then_some(Edit::SetChannel {
                    id: *id,
                    field: ChannelField::MixerTrack(index),
                })
            })
            .collect::<Vec<_>>();
        if !edits.is_empty() {
            apply_edit(
                Edit::Batch {
                    label: EditLabel(Cow::Borrowed(LINK_LABEL)),
                    edits,
                },
                cx,
            );
        }
    }

    pub(in crate::mixer) fn move_track(&mut self, delta: i16, cx: &mut Context<Self>) {
        let from = self.selected;
        let Some(index) = from.0.checked_add_signed(delta) else {
            return;
        };
        let to = MixerTrackIndex(index);
        let project = AppState::global(cx).project.read(cx).project();
        if let Some(edit) = reorder(project, from, to)
            && apply_edit(edit, cx)
        {
            self.set_selection(to, self.all_selected, cx);
        }
    }
}

/// Ctrl+right-click on a mute LED: unmutes every track and ends every solo,
/// as one undo step.
pub(in crate::mixer) fn unmute_all(cx: &mut App) -> bool {
    let project = AppState::global(cx).project.read(cx).project();
    let edits = project
        .mixer
        .tracks
        .iter()
        .enumerate()
        .flat_map(|(index, track)| {
            let index = MixerTrackIndex(index as u16);
            let muted = track.muted.then_some(Field::Muted(false));
            let solo = track.solo.then_some(Field::Solo(false));
            muted
                .into_iter()
                .chain(solo)
                .map(move |field| Edit::SetMixerTrack { index, field })
        })
        .collect::<Vec<_>>();
    !edits.is_empty()
        && apply_edit(
            Edit::Batch {
                label: EditLabel(Cow::Borrowed(UNMUTE_ALL_LABEL)),
                edits,
            },
            cx,
        )
}

/// Saves a non-empty name typed into `input`.
pub(in crate::mixer) fn rename(
    index: MixerTrackIndex,
    input: &Entity<InputState>,
    cx: &mut App,
) -> bool {
    let input = input.read(cx).value();
    let name = input.trim();
    if name.is_empty() {
        return false;
    }
    apply_field(index, Field::Name(name.to_owned()), cx)
}

pub(in crate::mixer) fn apply_field(index: MixerTrackIndex, field: Field, cx: &mut App) -> bool {
    let project = AppState::global(cx).project.read(cx).project();
    let Some(track) = project.mixer_track(index) else {
        return false;
    };
    let changed = match &field {
        Field::Name(value) => *value != track.name,
        Field::Color(value) => *value != track.color,
        Field::Volume(value) => *value != track.volume,
        Field::Pan(value) => *value != track.pan,
        Field::Muted(value) => *value != track.muted,
        Field::Solo(value) => *value != track.solo,
        Field::RouteTo(value) => *value != track.route_to,
        Field::PhaseInverted(value) => *value != track.phase_inverted,
        Field::SwapStereo(value) => *value != track.swap_stereo,
        Field::StereoSeparation(value) => *value != track.stereo_separation,
        Field::EffectsBypassed(value) => *value != track.effects_bypassed,
    };
    !changed || apply_edit(Edit::SetMixerTrack { index, field }, cx)
}

pub(in crate::mixer) fn apply_edit(edit: Edit, cx: &mut App) -> bool {
    let project: Entity<ProjectStore> = AppState::global(cx).project.clone();
    match project.update(cx, |store, cx| store.apply(edit, cx)) {
        Ok(()) => true,
        Err(error) => {
            tracing::warn!(%error, "mixer edit failed");
            false
        }
    }
}

fn reorder(project: &Project, from: MixerTrackIndex, to: MixerTrackIndex) -> Option<Edit> {
    if from == MixerTrackIndex::MASTER || to == MixerTrackIndex::MASTER || from == to {
        return None;
    }
    let from_track = project.mixer_track(from)?;
    let to_track = project.mixer_track(to)?;
    let mapped = |index| {
        if index == from {
            to
        } else if index == to {
            from
        } else {
            index
        }
    };
    let mut edits = Vec::new();
    for (index, track) in [(to, from_track), (from, to_track)] {
        let fields = [
            Field::Name(track.name.clone()),
            Field::Color(track.color),
            Field::Volume(track.volume),
            Field::Pan(track.pan),
            Field::Muted(track.muted),
            Field::Solo(track.solo),
            Field::PhaseInverted(track.phase_inverted),
            Field::SwapStereo(track.swap_stereo),
            Field::StereoSeparation(track.stereo_separation),
            // The effect chain stays at its index, so its FX master switch does too.
        ];
        edits.extend(
            fields
                .into_iter()
                .map(|field| Edit::SetMixerTrack { index, field }),
        );
    }
    // Routes, sends and channels follow the strip when its numeric index changes.
    for (index, track) in project.mixer.tracks.iter().enumerate() {
        let index = MixerTrackIndex(index as u16);
        let target = mapped(track.route_to);
        let destination = mapped(index);
        let Some(strip) = project.mixer_track(destination) else {
            continue;
        };
        if strip.route_to != target {
            edits.push(Edit::SetMixerTrack {
                index: destination,
                field: Field::RouteTo(target),
            });
        }
        let mut sends = track
            .sends
            .iter()
            .map(|send| MixerSend {
                to: mapped(send.to),
                ..*send
            })
            .collect::<Vec<_>>();
        sends.sort_by_key(|send| send.to);
        if strip.sends != sends {
            edits.push(Edit::SetMixerSends {
                index: destination,
                sends,
            });
        }
    }
    for channel in &project.channels {
        let target = mapped(channel.mixer_track);
        if target != channel.mixer_track {
            edits.push(Edit::SetChannel {
                id: channel.id,
                field: ChannelField::MixerTrack(target),
            });
        }
    }
    Some(Edit::Batch {
        label: EditLabel(Cow::Borrowed(MOVE_LABEL)),
        edits,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moving_inserts_keeps_their_routing_and_undo_restores_them() {
        let mut project = Project::new_default();
        let first = MixerTrackIndex(1);
        let second = MixerTrackIndex(2);
        let third = MixerTrackIndex(3);
        project.channels[0].mixer_track = first;
        project.channels[1].mixer_track = second;
        project.mixer.tracks[1].route_to = second;
        project.mixer.tracks[2].route_to = third;
        project.mixer.tracks[4].route_to = second;
        project.mixer.tracks[1].volume = 0.2;
        project.mixer.tracks[1].phase_inverted = true;
        project.mixer.tracks[1].swap_stereo = true;
        project.mixer.tracks[1].stereo_separation = -0.4;
        project.mixer.tracks[1].sends.push(MixerSend {
            to: MixerTrackIndex(5),
            level: 0.5,
        });
        project.mixer.tracks[4].sends.push(MixerSend {
            to: first,
            level: 0.7,
        });
        let before = project.clone();
        let edit = reorder(&project, first, second).unwrap();
        let undo = studio_core::apply(&mut project, edit).unwrap();
        assert_eq!(project.channels[0].mixer_track, second);
        assert_eq!(project.channels[1].mixer_track, first);
        assert_eq!(project.mixer.tracks[1].route_to, third);
        assert_eq!(project.mixer.tracks[2].route_to, first);
        assert_eq!(project.mixer.tracks[4].route_to, first);
        assert_eq!(project.mixer.tracks[2].volume, 0.2);
        let moved = &project.mixer.tracks[2];
        assert!(moved.phase_inverted && moved.swap_stereo);
        assert_eq!(moved.stereo_separation, -0.4);
        assert!(!project.mixer.tracks[1].phase_inverted);
        let send = |to, level| vec![MixerSend { to, level }];
        assert_eq!(project.mixer.tracks[2].sends, send(MixerTrackIndex(5), 0.5));
        assert!(project.mixer.tracks[1].sends.is_empty());
        assert_eq!(project.mixer.tracks[4].sends, send(second, 0.7));
        studio_core::apply(&mut project, undo).unwrap();
        assert_eq!(project, before);
        assert!(reorder(&project, first, MixerTrackIndex::MASTER).is_none());
    }
}
