//! Mixer strip controls.

use gpui::component::{
    Disableable as _, Sizable as _,
    button::Button,
    menu::{DropdownMenu as _, PopupMenuItem},
    tooltip::Tooltip,
};
use gpui::{
    App, Context, FocusHandle, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, WeakEntity, Window,
    div, px,
};
use studio_core::{MixerTrackField as Field, MixerTrackIndex, Project};
use studio_state::{AppState, ChangeScope, ProjectEvent};
use studio_ui::{Theme, theme};

use super::component::edits::apply_field;
use super::config::*;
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
        }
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
        let muted = !track.muted;
        let solo = !track.solo;
        let focus = self.focus.clone();
        let mixer = self.mixer.clone();
        let select = move |event: &gpui::MouseDownEvent, window: &mut Window, cx: &mut App| {
            if event.button == MouseButton::Left {
                focus.focus(window, cx);
                let _ = mixer.update(cx, |mixer, cx| mixer.select(index, cx));
            }
        };
        let mixer = self.mixer.clone();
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
                colors.panel_header
            } else {
                colors.panel
            })
            .capture_any_mouse_down(select)
            .child(
                div()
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
                        Theme::project_color(track.color)
                    })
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
                    .child(
                        div()
                            .text_xs()
                            .text_color(colors.text_muted)
                            .child(index.0.to_string()),
                    )
                    .child(div().truncate().text_xs().child(title)),
            )
            .child(
                div()
                    .w_full()
                    .h(px(FADER_AREA))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(FADER_GAP))
                    .child(div().w(palette.sizes.meter_width))
                    .child(controls::volume(index, track.volume)),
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

fn can_route(project: &Project, source: MixerTrackIndex, mut destination: MixerTrackIndex) -> bool {
    if source == MixerTrackIndex::MASTER || project.mixer_track(source).is_none() {
        return false;
    }
    for _ in &project.mixer.tracks {
        if destination == MixerTrackIndex::MASTER {
            return true;
        }
        if source == destination {
            return false;
        }
        let Some(track) = project.mixer_track(destination) else {
            return false;
        };
        destination = track.route_to;
    }
    false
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
    }
}
