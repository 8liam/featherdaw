//! Mixer strip controls.

use gpui::component::{
    Disableable as _, Sizable as _,
    button::Button,
    input::{Input, InputEvent, InputState},
    menu::{DropdownMenu as _, PopupMenuItem},
    tooltip::Tooltip,
};
use gpui::{
    AnyElement, App, AppContext as _, Context, FocusHandle, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _,
    WeakEntity, Window, div, px,
};
use studio_core::{MixerTrackField as Field, MixerTrackIndex, Project};
use studio_state::{AppState, ChangeScope, ProjectEvent};
use studio_ui::{Theme, format_db, labeled, theme};

use super::component::edits::{apply_field, rename};
use super::config::*;
use super::sends::incoming_send;
use super::types::{Mixer, TrackControls};

mod controls;

impl TrackControls {
    pub(crate) fn new(
        index: MixerTrackIndex,
        mixer: WeakEntity<Mixer>,
        focus: FocusHandle,
        cx: &mut Context<Self>,
    ) -> Self {
        let project = AppState::global(cx).project.clone();
        cx.subscribe(&project, |_, _, event, cx| {
            if matches!(
                event,
                ProjectEvent::Loaded | ProjectEvent::Changed(ChangeScope::Mixer | ChangeScope::All)
            ) {
                cx.notify();
            }
        })
        .detach();
        Self {
            index,
            mixer,
            focus,
            chosen: index == MixerTrackIndex::MASTER,
            selected: MixerTrackIndex::MASTER,
            live_volume: None,
            rename: None,
        }
    }

    /// Replaces the name with a text field. Enter or leaving the field saves it.
    pub(crate) fn start_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let project = AppState::global(cx).project.read(cx).project();
        let Some(name) = project
            .mixer_track(self.index)
            .map(|track| track.name.clone())
        else {
            return;
        };
        let input = cx.new(|cx| {
            let mut input = InputState::new(window, cx);
            input.set_value(name, window, cx);
            input.select_all(window, cx);
            input.focus(window, cx);
            input
        });
        let subscription = cx.subscribe_in(&input, window, |this, input, event, window, cx| {
            let enter = matches!(event, InputEvent::PressEnter { .. });
            if (enter || matches!(event, InputEvent::Blur)) && this.rename.take().is_some() {
                rename(this.index, input, cx);
                if enter {
                    this.focus.focus(window, cx);
                }
                cx.notify();
            }
        });
        self.rename = Some((input, subscription));
        cx.notify();
    }
}

impl Render for TrackControls {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme(cx);
        let colors = palette.colors;
        let index = self.index;
        let project = AppState::global(cx).project.read(cx).project();
        let Some(track) = project.mixer_track(index) else {
            return div().into_any_element();
        };
        let chosen = self.chosen;
        let title = track.name.clone();
        let shown_volume = self.live_volume.unwrap_or(track.volume);
        let muted = !track.muted;
        let solo = !track.solo;
        let focus = self.focus.clone();
        let mixer = self.mixer.clone();
        // Moving focus away would end a rename the pointer is editing.
        let renaming = self.rename.is_some();
        let select = move |event: &gpui::MouseDownEvent, window: &mut Window, cx: &mut App| {
            if event.button == MouseButton::Left {
                if !renaming {
                    focus.focus(window, cx);
                }
                let _ = mixer.update(cx, |mixer, cx| mixer.select(index, cx));
            }
        };
        div()
            .id(("mixer-track", u64::from(index.0)))
            .w_full()
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .items_center()
            .border_r_1()
            .border_color(colors.border)
            .bg(if chosen {
                colors.selection
            } else {
                colors.panel
            })
            .capture_any_mouse_down(select)
            .child(self.name_field(chosen, title, &palette, track.color, project))
            .child(
                div()
                    .w_full()
                    .h(px(FADER_AREA))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(FADER_GAP))
                    .child(div().w(palette.sizes.meter_width))
                    .child(controls::volume(index, track.volume, cx.weak_entity())),
            )
            .child(
                div()
                    .h(px(READOUT_HEIGHT))
                    .text_xs()
                    .text_color(if chosen {
                        colors.text
                    } else {
                        colors.text_muted
                    })
                    .child(format_db(shown_volume)),
            )
            .child(controls::pan(index, track.pan))
            .child(
                div()
                    .flex()
                    .gap_1()
                    .my_1()
                    .child(
                        Button::new("mute")
                            .xsmall()
                            .label("M")
                            .tooltip(MUTE_LABEL)
                            .toggled(track.muted)
                            .on_click(move |_, _, cx| {
                                apply_field(index, Field::Muted(muted), cx);
                            }),
                    )
                    .child(
                        Button::new("solo")
                            .xsmall()
                            .label("S")
                            .tooltip(SOLO_LABEL)
                            .toggled(track.solo)
                            .on_click(move |_, _, cx| {
                                apply_field(index, Field::Solo(solo), cx);
                            }),
                    ),
            )
            .child(route_control(index, track.route_to))
            .into_any_element()
    }
}

impl TrackControls {
    /// Track number and name, or the rename field. A click selects the track
    /// and a double click renames it.
    fn name_field(
        &self,
        chosen: bool,
        title: String,
        palette: &Theme,
        color: studio_core::Rgb,
        project: &Project,
    ) -> AnyElement {
        let colors = palette.colors;
        let index = self.index;
        let mixer = self.mixer.clone();
        let badge = send_badge(project, self.selected, index);
        let header = div()
            .id("name")
            .w_full()
            .h(px(STRIP_TOP))
            .px_1()
            .flex()
            .flex_col()
            .justify_center()
            .border_t_2()
            .border_color(if chosen {
                colors.accent
            } else {
                Theme::project_color(color)
            })
            .child(
                div()
                    .flex()
                    .justify_between()
                    .gap_1()
                    .text_xs()
                    .child(
                        div()
                            .text_color(if chosen {
                                colors.accent
                            } else {
                                colors.text_muted
                            })
                            .child(index.0.to_string()),
                    )
                    .children(badge.map(|badge| {
                        div()
                            .id("send-badge")
                            .px_1()
                            .rounded_sm()
                            .truncate()
                            .bg(colors.accent)
                            .text_color(colors.panel)
                            .tooltip(move |window, cx| {
                                Tooltip::new(badge.hint.clone()).build(window, cx)
                            })
                            .child(badge.text)
                    })),
            );
        if let Some((input, _)) = &self.rename {
            return header.child(Input::new(input).xsmall()).into_any_element();
        }
        header
            .cursor_pointer()
            .tooltip(|window, cx| Tooltip::new(NAME_HINT).build(window, cx))
            .on_click(move |event, window, cx| {
                let _ = mixer.update(cx, |mixer, cx| {
                    mixer.select(index, cx);
                    if event.click_count() == 2 {
                        mixer.rename(window, cx);
                    }
                });
            })
            .child(div().truncate().text_xs().child(title))
            .into_any_element()
    }
}

struct SendBadge {
    text: String,
    hint: String,
}

/// "From N" on a track the selected track sends to, otherwise "Sends N" on a
/// track with sends of its own.
fn send_badge(
    project: &Project,
    selected: MixerTrackIndex,
    index: MixerTrackIndex,
) -> Option<SendBadge> {
    if let Some(level) = incoming_send(project, selected, index) {
        return Some(SendBadge {
            text: format!("{RECEIVES_BADGE} {}", selected.0),
            hint: labeled(SEND_LEVEL_LABEL, &format_db(level)).to_string(),
        });
    }
    let sends = &project.mixer_track(index)?.sends;
    if sends.is_empty() {
        return None;
    }
    let targets = sends
        .iter()
        .map(|send| send.to.0.to_string())
        .collect::<Vec<_>>()
        .join(", ");
    Some(SendBadge {
        text: format!("{SENDS_BADGE} {}", sends.len()),
        hint: format!("{SENDS_BADGE_HINT} {targets}"),
    })
}

fn route_control(index: MixerTrackIndex, target: MixerTrackIndex) -> impl IntoElement {
    let master = index == MixerTrackIndex::MASTER;
    Button::new("route")
        .xsmall()
        .w_full()
        .label(if master {
            "Output".to_owned()
        } else {
            format!("To {}", target.0)
        })
        .tooltip(if master {
            "Master output"
        } else {
            "Route track"
        })
        .dropdown_caret(!master)
        .disabled(master)
        .dropdown_menu(move |menu, _, cx| {
            let project = AppState::global(cx).project.read(cx).project();
            project.mixer.tracks.iter().enumerate().fold(
                menu.scrollable(true).max_h(px(ROUTE_MENU_HEIGHT)),
                |menu, (destination, track)| {
                    let destination = MixerTrackIndex(destination as u16);
                    let valid = can_route(project, index, destination);
                    menu.item(
                        PopupMenuItem::new(format!("{}  {}", destination.0, track.name))
                            .disabled(!valid)
                            .checked(target == destination)
                            .on_click(move |_, _, cx| route(index, destination, cx)),
                    )
                },
            )
        })
}

fn route(index: MixerTrackIndex, destination: MixerTrackIndex, cx: &mut App) {
    let project = AppState::global(cx).project.read(cx).project();
    if can_route(project, index, destination) {
        apply_field(index, Field::RouteTo(destination), cx);
    }
}

fn can_route(project: &Project, source: MixerTrackIndex, destination: MixerTrackIndex) -> bool {
    source != MixerTrackIndex::MASTER
        && source != destination
        && project.can_route(source, destination)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_picker_prevents_a_cycle_and_leaves_master_fixed() {
        let mut project = Project::new_default();
        let master = MixerTrackIndex::MASTER;
        let source = MixerTrackIndex(1);
        let middle = MixerTrackIndex(2);
        let end = MixerTrackIndex(3);
        project.mixer.tracks[2].route_to = source;
        project.mixer.tracks[3].route_to = middle;
        assert!(can_route(&project, source, master));
        assert!(!can_route(&project, source, end));
        assert!(!can_route(&project, source, source));
        assert!(!can_route(&project, master, end));
        // A send from 4 into 1 makes routing 1 into 4 a loop.
        project.mixer.tracks[4].sends.push(studio_core::MixerSend {
            to: source,
            level: 1.0,
        });
        assert!(!can_route(&project, source, MixerTrackIndex(4)));
    }
}
