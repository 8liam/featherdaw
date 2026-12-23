//! Post-fader sends of the selected mixer track.

use gpui::component::{
    Sizable as _,
    button::ButtonVariants as _,
    menu::{DropdownMenu as _, PopupMenuItem},
};
use gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _, div,
    prelude::FluentBuilder as _, px,
};
use studio_core::{
    AutomationTarget, DEFAULT_MIXER_SEND_LEVEL, LinkAction, LinkTarget, MIXER_SEND_LEVEL_MAX,
    MixerSend, MixerTrackIndex, Project,
};
use studio_state::AppState;
use studio_ui::TooltipExt as _;
use studio_ui::{FlGlyph, FlIcon, Knob, KnobSize, ThemeColors, format_db, labeled};

use super::config::*;

/// Whether a track can be picked as a new send target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SendTarget {
    /// A send can be added.
    Available,
    /// The track already receives a send from this one.
    Existing,
    /// The track is the sender itself, or a send would close a loop.
    Blocked,
}

/// Every mixer track with whether `from` can send to it.
pub(crate) fn send_targets(
    project: &Project,
    from: MixerTrackIndex,
) -> Vec<(MixerTrackIndex, SendTarget)> {
    if project.mixer_track(from).is_none() {
        return Vec::new();
    }
    (0..project.mixer.tracks.len())
        .filter_map(|index| {
            let to = MixerTrackIndex(index as u16);
            send_target(project, from, to).map(|state| (to, state))
        })
        .collect()
}

/// Whether `from` can send to `to`, or `None` when `from` does not exist.
pub(crate) fn send_target(
    project: &Project,
    from: MixerTrackIndex,
    to: MixerTrackIndex,
) -> Option<SendTarget> {
    let track = project.mixer_track(from)?;
    Some(if track.send(to).is_some() {
        SendTarget::Existing
    } else if to != from && project.can_send(from, to) {
        SendTarget::Available
    } else {
        SendTarget::Blocked
    })
}

/// Level of the send from `from` into `to`, if there is one.
pub(crate) fn incoming_send(
    project: &Project,
    from: MixerTrackIndex,
    to: MixerTrackIndex,
) -> Option<f32> {
    if from == to {
        return None;
    }
    project.mixer_track(from)?.send(to).map(|send| send.level)
}

/// Whether the send from `from` into `to` is sidechain-only.
pub(crate) fn sidechain_send(
    project: &Project,
    from: MixerTrackIndex,
    to: MixerTrackIndex,
) -> bool {
    project
        .mixer_track(from)
        .and_then(|track| track.send(to))
        .is_some_and(|send| send.sidechain)
}

/// Send rows and the "add send" menu for `index`.
pub(super) fn send_section(index: MixerTrackIndex, cx: &App) -> AnyElement {
    let colors = studio_ui::theme(cx).colors;
    let project = AppState::global(cx).project.read(cx).project();
    // The master track has no sends.
    let Some(track) = project
        .mixer_track(index)
        .filter(|_| index != MixerTrackIndex::MASTER)
    else {
        return div().into_any_element();
    };
    let rows = track
        .sends
        .iter()
        .map(|send| {
            let name = project
                .mixer_track(send.to)
                .map_or_else(String::new, |target| target.name.clone());
            send_row(index, *send, name, colors)
        })
        .collect::<Vec<_>>();
    div()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .border_t_1()
        .border_color(colors.border)
        .child(
            list_line()
                .truncate()
                .text_color(colors.text_muted)
                .child(format!("{SENDS_TITLE}: {}", track.name)),
        )
        .when(rows.is_empty(), |section| {
            section.child(
                list_line()
                    .text_color(colors.text_muted)
                    .child(NO_SENDS_LABEL),
            )
        })
        .children(rows)
        .child(add_send_button(index, colors))
        .into_any_element()
}

/// A line of text in the sends or inputs, as high as their rows.
pub(super) fn list_line() -> gpui::Div {
    div()
        .h(px(LIST_ROW_HEIGHT))
        .flex_none()
        .line_height(px(LIST_ROW_HEIGHT))
        .text_xs()
}

fn send_row(
    from: MixerTrackIndex,
    send: MixerSend,
    name: String,
    colors: ThemeColors,
) -> AnyElement {
    let to = send.to;
    div()
        .id(("send", u64::from(to.0)))
        .h(px(LIST_ROW_HEIGHT))
        .flex()
        .items_center()
        .gap_1()
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap_1()
                .text_xs()
                .text_color(colors.accent)
                .child(
                    FlGlyph::new(FlIcon::Route)
                        .size(px(SEND_GLYPH_SIZE))
                        .color(colors.accent),
                )
                .child(to.0.to_string())
                .when(send.sidechain, |label| {
                    label.child(div().text_color(colors.text_muted).child(SIDECHAIN_TAG))
                }),
        )
        .child(div().flex_1().min_w_0().truncate().text_xs().child(name))
        .child(level_knob(from, to, send.level))
        .child(
            studio_ui::button("remove-send")
                .xsmall()
                .ghost()
                .child(
                    FlGlyph::new(FlIcon::Close)
                        .size(px(SEND_GLYPH_SIZE))
                        .color(colors.text),
                )
                .tip(REMOVE_SEND_LABEL)
                .on_click(move |_, _, cx| remove_send(from, to, cx)),
        )
        .into_any_element()
}

fn level_knob(from: MixerTrackIndex, to: MixerTrackIndex, level: f32) -> Knob {
    Knob::new("send-level", level / MIXER_SEND_LEVEL_MAX)
        .default_value(DEFAULT_MIXER_SEND_LEVEL / MIXER_SEND_LEVEL_MAX)
        .size(KnobSize::Compact)
        .label(SEND_LEVEL_LABEL.into())
        .value_text(|value| format_db(send_level(value)).into())
        .on_change(move |value, _, cx| {
            let level = send_level(value);
            let engine = AppState::global(cx).engine.clone();
            engine.update(cx, |engine, _| {
                engine.set_mixer_send_level(from.0, to.0, level);
            });
            let workspace = AppState::global(cx).workspace.clone();
            workspace.update(cx, |workspace, cx| {
                workspace.set_hint(labeled(SEND_LEVEL_LABEL, &format_db(level)).to_string(), cx);
            });
        })
        .on_commit(move |value, _, cx| set_send(from, to, send_level(value), cx))
        .context_action(crate::automation_menu::automation_action(
            crate::automation_menu::CREATE_AUTOMATION,
            AutomationTarget::SendLevel { track: from, to },
        ))
        .context_action(crate::automation_menu::link_action(LinkTarget::Action(
            LinkAction::MixerSend { track: from, to },
        )))
}

fn send_level(normalized: f32) -> f32 {
    normalized.clamp(0.0, 1.0) * MIXER_SEND_LEVEL_MAX
}

fn add_send_button(from: MixerTrackIndex, colors: ThemeColors) -> impl IntoElement {
    studio_ui::button("add-send")
        .xsmall()
        .w_full()
        .child(
            FlGlyph::new(FlIcon::Send)
                .size(px(SEND_GLYPH_SIZE))
                .color(colors.text),
        )
        .label(ADD_SEND_LABEL)
        .dropdown_menu(move |menu, _, cx| {
            let project = AppState::global(cx).project.read(cx).project();
            send_targets(project, from)
                .into_iter()
                .filter(|(to, _)| *to != from)
                .fold(
                    menu.scrollable(true).max_h(px(ROUTE_MENU_HEIGHT)),
                    |menu, (to, state)| {
                        let name = project
                            .mixer_track(to)
                            .map_or("", |track| track.name.as_str());
                        menu.item(
                            PopupMenuItem::new(format!("{}  {name}", to.0))
                                .disabled(state == SendTarget::Blocked)
                                .checked(state == SendTarget::Existing)
                                .on_click(move |_, _, cx| match state {
                                    SendTarget::Available => {
                                        set_send(from, to, DEFAULT_MIXER_SEND_LEVEL, cx);
                                    }
                                    SendTarget::Existing => remove_send(from, to, cx),
                                    SendTarget::Blocked => {}
                                }),
                        )
                    },
                )
        })
}

pub(super) fn set_send(from: MixerTrackIndex, to: MixerTrackIndex, level: f32, cx: &mut App) {
    let project = AppState::global(cx).project.clone();
    if let Err(error) = project.update(cx, |store, cx| store.set_mixer_send(from, to, level, cx)) {
        tracing::warn!(%error, "setting a mixer send failed");
    }
}

/// Adds a sidechain send at the default level or flips an existing send's kind.
pub(super) fn set_sidechain(
    from: MixerTrackIndex,
    to: MixerTrackIndex,
    sidechain: bool,
    cx: &mut App,
) {
    let project = AppState::global(cx).project.clone();
    if let Err(error) = project.update(cx, |store, cx| {
        store.set_mixer_sidechain(from, to, sidechain, cx)
    }) {
        tracing::warn!(%error, "setting a sidechain send failed");
    }
}

pub(super) fn remove_send(from: MixerTrackIndex, to: MixerTrackIndex, cx: &mut App) {
    let project = AppState::global(cx).project.clone();
    if let Err(error) = project.update(cx, |store, cx| store.remove_mixer_send(from, to, cx)) {
        tracing::warn!(%error, "removing a mixer send failed");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(project: &Project, from: u16, to: u16) -> SendTarget {
        send_targets(project, MixerTrackIndex(from))[usize::from(to)].1
    }

    #[test]
    fn self_and_loops_are_blocked() {
        let mut project = Project::new_default();
        assert_eq!(state(&project, 1, 1), SendTarget::Blocked);
        assert_eq!(state(&project, 1, 2), SendTarget::Available);
        project.mixer.tracks[2]
            .sends
            .push(MixerSend::audio(MixerTrackIndex(1), 1.0));
        // 2 already feeds 1, so 1 cannot feed 2.
        assert_eq!(state(&project, 1, 2), SendTarget::Blocked);
        // A route from 3 into 1 blocks a send from 1 into 3 the same way.
        project.mixer.tracks[3].route_to = MixerTrackIndex(1);
        assert_eq!(state(&project, 1, 3), SendTarget::Blocked);
    }

    #[test]
    fn adding_marks_existing_and_removing_frees_the_target() {
        let mut project = Project::new_default();
        let (from, to) = (MixerTrackIndex(1), MixerTrackIndex(4));
        project.mixer.tracks[1]
            .sends
            .push(MixerSend::audio(to, 0.5));
        assert_eq!(state(&project, 1, 4), SendTarget::Existing);
        assert_eq!(incoming_send(&project, from, to), Some(0.5));
        assert_eq!(incoming_send(&project, to, from), None);
        project.mixer.tracks[1].sends.clear();
        assert_eq!(state(&project, 1, 4), SendTarget::Available);
        assert_eq!(incoming_send(&project, from, to), None);
    }

    #[test]
    fn missing_tracks_have_no_targets() {
        let project = Project::new_default();
        assert!(send_targets(&project, MixerTrackIndex(u16::MAX)).is_empty());
    }

    #[test]
    fn knob_scale_maps_to_the_level_range() {
        assert_eq!(send_level(0.0), 0.0);
        assert_eq!(send_level(1.0), MIXER_SEND_LEVEL_MAX);
        assert_eq!(send_level(2.0), MIXER_SEND_LEVEL_MAX);
    }
}
