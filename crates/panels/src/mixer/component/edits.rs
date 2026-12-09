//! Mixer actions and structural edits.

use std::borrow::Cow;

use gpui::component::{
    Sizable as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    input::{Input, InputEvent, InputState},
};
use gpui::{
    App, AppContext as _, Context, Entity, Focusable as _, ParentElement as _, Styled as _, Window,
    div, px,
};
use studio_core::{
    ChannelField, Edit, EditLabel, MixerTrackField as Field, MixerTrackIndex, Project,
};
use studio_state::{AppState, ProjectStore};

use crate::mixer::{
    config::{LINK_LABEL, MOVE_LABEL, RENAME_LABEL, RENAME_WIDTH},
    types::Mixer,
};

impl Mixer {
    pub(in crate::mixer) fn rename(&self, window: &mut Window, cx: &mut Context<Self>) {
        let project = AppState::global(cx).project.clone();
        let index = self.selected;
        let Some(track) = project.read(cx).project().mixer_track(index) else {
            return;
        };
        let name = track.name.clone();
        let input = cx.new(|cx| InputState::new(window, cx).default_value(name));
        cx.subscribe_in(&input, window, move |_, input, event, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) && rename(index, input, cx) {
                window.close_dialog(cx);
            }
        })
        .detach();
        let focus = input.read(cx).focus_handle(cx);
        window.open_dialog(cx, move |dialog, _, _| {
            let input_for_save = input.clone();
            dialog
                .title(RENAME_LABEL)
                .w(px(RENAME_WIDTH))
                .child(Input::new(&input).small())
                .footer(
                    div()
                        .flex()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("cancel-track-name")
                                .small()
                                .label("Cancel")
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        )
                        .child(
                            Button::new("save-track-name")
                                .small()
                                .primary()
                                .label("Save")
                                .on_click(move |_, window, cx| {
                                    if rename(index, &input_for_save, cx) {
                                        window.close_dialog(cx);
                                    }
                                }),
                        ),
                )
        });
        window.defer(cx, move |window, cx| focus.focus(window, cx));
    }

    pub(super) fn toggle_solo(&self, cx: &mut Context<Self>) {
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

    pub(super) fn link_channels(&self, cx: &mut Context<Self>) {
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

    pub(super) fn move_track(&mut self, delta: i16, cx: &mut Context<Self>) {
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

fn rename(index: MixerTrackIndex, input: &Entity<InputState>, cx: &mut App) -> bool {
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
        ];
        edits.extend(
            fields
                .into_iter()
                .map(|field| Edit::SetMixerTrack { index, field }),
        );
    }
    // Routes and channels follow the strip when its numeric index changes.
    for (index, track) in project.mixer.tracks.iter().enumerate() {
        let index = MixerTrackIndex(index as u16);
        let target = mapped(track.route_to);
        let destination = mapped(index);
        if project
            .mixer_track(destination)
            .is_some_and(|strip| strip.route_to != target)
        {
            edits.push(Edit::SetMixerTrack {
                index: destination,
                field: Field::RouteTo(target),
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
        let before = project.clone();
        let edit = reorder(&project, first, second).unwrap();
        let undo = studio_core::apply(&mut project, edit).unwrap();
        assert_eq!(project.channels[0].mixer_track, second);
        assert_eq!(project.channels[1].mixer_track, first);
        assert_eq!(project.mixer.tracks[1].route_to, third);
        assert_eq!(project.mixer.tracks[2].route_to, first);
        assert_eq!(project.mixer.tracks[4].route_to, first);
        assert_eq!(project.mixer.tracks[2].volume, 0.2);
        studio_core::apply(&mut project, undo).unwrap();
        assert_eq!(project, before);
        assert!(reorder(&project, first, MixerTrackIndex::MASTER).is_none());
    }
}
