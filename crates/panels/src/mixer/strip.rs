//! Mixer strip controls.

use gpui::component::{
    Disableable as _, Sizable as _,
    button::Button,
    menu::{DropdownMenu as _, PopupMenuItem},
    tooltip::Tooltip,
};
use gpui::{
    App, Context, Entity, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _,
    StatefulInteractiveElement as _, StyleRefinement, Styled as _, div, px,
};
use studio_core::{MixerTrack, MixerTrackField as Field, MixerTrackIndex, Project};
use studio_state::AppState;
use studio_ui::{Theme, theme};

use super::component::edits::apply_field;
use super::config::*;
use super::types::{Mixer, TrackMeter};

mod controls;

impl Mixer {
    pub(crate) fn strip(
        &self,
        index: MixerTrackIndex,
        track: &MixerTrack,
        meter: &Entity<TrackMeter>,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let palette = *theme(cx);
        let colors = palette.colors;
        let chosen = self.selected == index || self.all_selected;
        let is_master = index == MixerTrackIndex::MASTER;
        let title = track.name.clone();
        let muted = !track.muted;
        let solo = !track.solo;
        let focus = self.focus_handle.clone();
        let select = cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
            if event.button == MouseButton::Left {
                focus.focus(window, cx);
                this.select(index, cx);
            }
        });
        div()
            .id(("mixer-track", u64::from(index.0)))
            .w(px(STRIP_WIDTH))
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
                    .on_click(
                        cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                            this.select(index, cx);
                            if event.click_count() == 2 {
                                this.rename(window, cx);
                            }
                        }),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(colors.text_muted)
                            .child(if is_master {
                                MASTER_LABEL.to_owned()
                            } else {
                                index.0.to_string()
                            }),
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
                    .gap_1()
                    .child(
                        meter.clone().cached(
                            StyleRefinement::default()
                                .w(palette.sizes.meter_width)
                                .h(palette.sizes.fader_height)
                                .flex_shrink_0(),
                        ),
                    )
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
