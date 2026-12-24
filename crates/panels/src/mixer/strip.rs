//! Mixer strip controls.

use gpui::component::{
    Disableable as _, Sizable as _,
    input::{Input, InputEvent, InputState},
    menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenu, PopupMenuItem},
};
use gpui::{
    AnyElement, App, AppContext as _, Context, FocusHandle, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement as _, PathBuilder, Pixels, Render, Role,
    StatefulInteractiveElement as _, Styled as _, WeakEntity, Window, canvas, div, point,
    prelude::FluentBuilder as _, px,
};
use studio_core::{
    ChannelIcon, DEFAULT_MIXER_SEND_LEVEL, MixerTrack, MixerTrackField as Field, MixerTrackIndex,
    MonitorMode, Project, Rgb,
};
use studio_state::actions::{ResampleSource, request_resample};
use studio_state::{AppState, ChangeScope, ProjectEvent};
use studio_ui::{ControlExt as _, TooltipExt as _};
use studio_ui::{FlGlyph, FlIcon, Theme, format_db, labeled, theme};

use super::component::edits::{apply_field, rename, unmute_all};
use super::config::*;
use super::sends::{
    SendTarget, incoming_send, remove_send, send_target, set_send, set_sidechain, sidechain_send,
};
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
            current: false,
            selected: MixerTrackIndex::MASTER,
            live_volume: None,
            rename: None,
            fader_stretch: px(0.0),
        }
    }

    /// Height of a strip, from the number cell down to the send switch, with
    /// `stretch` added to the fader.
    pub(crate) fn height(palette: &Theme, stretch: Pixels) -> Pixels {
        px(FADER_TOP + GROUP_GAP * 2.0 + READOUT_HEIGHT + SEND_ROW_HEIGHT)
            + palette.sizes.fader_height
            + stretch
    }

    /// Shows another track, as the docked "C" strip does. Ends a rename.
    pub(crate) fn set_index(&mut self, index: MixerTrackIndex, cx: &mut Context<Self>) {
        if self.index != index {
            self.index = index;
            self.rename = None;
            self.live_volume = None;
            cx.notify();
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
        let shown_volume = self.live_volume.unwrap_or(track.volume);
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
        let fader_height = palette.sizes.fader_height + self.fader_stretch;
        let strip = div()
            .id(("mixer-track", u64::from(index.0)))
            .role(Role::Group)
            .aria_label(track.name.clone());
        // Left and Right pick a track; Tab walks the controls of the docked
        // strips, which show the master and the picked track.
        let docked = self.current || index == MixerTrackIndex::MASTER;
        strip
            .w_full()
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .items_center()
            .border_r_1()
            .border_color(colors.border)
            .bg(if chosen {
                colors.selected
            } else {
                colors.panel
            })
            .capture_any_mouse_down(select)
            .child(self.number_cell(chosen, &palette))
            .child(self.name_field(track, docked, cx))
            .child(tools_row(index, track, docked, cx))
            .child(record_row(index, track, docked, cx))
            .child(
                div()
                    .h(px(PAN_ROW_HEIGHT))
                    .flex_none()
                    .mt(px(GROUP_GAP))
                    .flex()
                    .items_center()
                    .gap(px(PAN_GAP))
                    .child(controls::pan(index, track.pan).tab_stop(docked))
                    .child(controls::separation(index, track.stereo_separation).tab_stop(docked)),
            )
            .child(
                div()
                    .h(px(LED_ROW_HEIGHT))
                    .flex_none()
                    .mt(px(GROUP_GAP))
                    .flex()
                    .items_center()
                    .child(mute_led(index, track, docked, cx)),
            )
            .child(
                div()
                    .debug_selector(move || format!("mixer-fader-{index}", index = index.0))
                    .h(fader_height)
                    .flex_none()
                    .mt(px(GROUP_GAP))
                    // Room for the meter, which the mixer lays over the strip.
                    .pr(px(METER_GAP) + palette.sizes.meter_width)
                    .child(
                        controls::volume(index, track.volume, chosen, cx.weak_entity())
                            .tab_stop(docked)
                            .height(fader_height),
                    ),
            )
            .child(
                div()
                    .h(px(READOUT_HEIGHT))
                    .flex_none()
                    .mt(px(GROUP_GAP))
                    .text_xs()
                    .text_color(if chosen {
                        colors.text
                    } else {
                        colors.text_muted
                    })
                    .child(format_db(shown_volume)),
            )
            .child(
                div()
                    .h(px(SEND_ROW_HEIGHT))
                    .flex_none()
                    .mt(px(GROUP_GAP))
                    .flex()
                    .items_center()
                    .children(send_switch(project, self.selected, index, docked, cx)),
            )
            .into_any_element()
    }
}

impl TrackControls {
    /// "M" for master, "C" for the current strip, otherwise the track number.
    fn number_cell(&self, chosen: bool, palette: &Theme) -> impl IntoElement + use<> {
        let colors = palette.colors;
        let text = if self.current {
            CURRENT_CELL.to_owned()
        } else if self.index == MixerTrackIndex::MASTER {
            MASTER_CELL.to_owned()
        } else {
            self.index.0.to_string()
        };
        div()
            .w_full()
            .h(px(NUMBER_HEIGHT))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .text_xs()
            .bg(if chosen {
                colors.accent
            } else {
                colors.panel_header
            })
            .text_color(if chosen {
                colors.accent_ink
            } else {
                colors.text_muted
            })
            .child(text)
    }

    /// Track name, or the rename field. A double click renames.
    ///
    /// FL draws the name rotated; GPUI cannot rotate text, so it is a compact
    /// horizontal line.
    fn name_field(&self, track: &MixerTrack, tab_stop: bool, cx: &App) -> AnyElement {
        let index = self.index;
        let mixer = self.mixer.clone();
        let header = div()
            .id("name")
            .w_full()
            .h(px(NAME_HEIGHT))
            .flex_none()
            .px_1()
            .flex()
            .items_center()
            .justify_center()
            .border_t_2()
            .border_color(Theme::project_color(track.color));
        if let Some((input, _)) = &self.rename {
            return header.child(Input::new(input).xsmall()).into_any_element();
        }
        let middle = mixer.clone();
        let menu = mixer.clone();
        let current = (track.color, track.icon);
        // The icon takes the track color, so it reads as the track's.
        let icon_color = Theme::project_color(track.color);
        header
            .cursor_pointer()
            .tip(NAME_HINT)
            .control_when(tab_stop, Role::Button, theme(cx).colors)
            .aria_label(track.name.clone())
            .aria_description(NAME_HINT)
            .on_click(move |event, window, cx| {
                let _ = mixer.update(cx, |mixer, cx| {
                    mixer.select(index, cx);
                    if event.is_keyboard() || event.click_count() == 2 {
                        mixer.rename(window, cx);
                    }
                });
            })
            .on_mouse_down(MouseButton::Middle, move |_, window, cx| {
                let _ = middle.update(cx, |mixer, cx| {
                    mixer.select(index, cx);
                    mixer.rename(window, cx);
                });
                cx.stop_propagation();
            })
            .context_menu(move |popup, window, cx| {
                let popup = name_menu(popup, &menu, index, current, window, cx);
                crate::controllers::mixer_items(popup, index, window, cx)
            })
            .gap(px(TOOL_GAP))
            .children(track.icon.map(|icon| {
                FlGlyph::new(FlIcon::for_channel_icon(icon))
                    .size(px(NAME_ICON_SIZE))
                    .color(icon_color)
            }))
            .child(div().truncate().text_xs().child(track.name.clone()))
            .into_any_element()
    }
}

/// The name's right-click menu: rename, the icon, then the color presets.
fn name_menu(
    menu: PopupMenu,
    mixer: &WeakEntity<Mixer>,
    index: MixerTrackIndex,
    (current, current_icon): (Rgb, Option<ChannelIcon>),
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let rename = mixer.clone();
    let menu = menu
        .item(
            PopupMenuItem::new(RENAME_LABEL).on_click(move |_, window, cx| {
                let _ = rename.update(cx, |mixer, cx| {
                    mixer.select(index, cx);
                    mixer.rename(window, cx);
                });
            }),
        )
        .submenu(ICON_LABEL, window, cx, move |menu, _, _| {
            studio_ui::CHANNEL_ICON_CHOICES
                .into_iter()
                .fold(menu, |menu, (label, icon)| {
                    menu.item(
                        PopupMenuItem::new(label)
                            .checked(icon == current_icon)
                            .on_click(move |_, _, cx| {
                                apply_field(index, Field::Icon(icon), cx);
                            }),
                    )
                })
        })
        .separator();
    // The master is the whole song, which export renders.
    let menu = if index == MixerTrackIndex::MASTER {
        menu
    } else {
        [(RESAMPLE_LABEL, false), (RESAMPLE_REPLACE_LABEL, true)]
            .into_iter()
            .fold(menu, |menu, (label, replace)| {
                menu.item(PopupMenuItem::new(label).on_click(move |_, _, cx| {
                    request_resample(ResampleSource::MixerTrack(index), replace, cx);
                }))
            })
            .separator()
    };
    let menu = menu.label(COLOR_LABEL);
    TRACK_COLORS.iter().fold(menu, |menu, &(label, value)| {
        let color = Rgb(value);
        menu.item(
            PopupMenuItem::new(label)
                .checked(color == current)
                .on_click(move |_, _, cx| {
                    apply_field(index, Field::Color(color), cx);
                }),
        )
    })
}

/// A small square switch of the tools rows.
fn tool_toggle(
    id: &'static str,
    on: bool,
    hint: &'static str,
    index: MixerTrackIndex,
    field: Field,
    tab_stop: bool,
    cx: &App,
) -> gpui::Stateful<gpui::Div> {
    let colors = theme(cx).colors;
    div()
        .id(id)
        .size(px(TOOL_SIZE))
        .rounded(px(SEND_CORNER))
        .flex()
        .items_center()
        .justify_center()
        .text_xs()
        .bg(if on { colors.accent } else { colors.tool_face })
        .text_color(if on {
            colors.accent_ink
        } else {
            colors.text_muted
        })
        .cursor_pointer()
        .tip(hint)
        .control_when(tab_stop, Role::Button, colors)
        .on_click(move |_, _, cx| {
            apply_field(index, field.clone(), cx);
        })
}

/// Phase invert, stereo swap and the FX master switch, left to right.
fn tools_row(
    index: MixerTrackIndex,
    track: &MixerTrack,
    tab_stop: bool,
    cx: &App,
) -> impl IntoElement + use<> {
    let colors = theme(cx).colors;
    let (phase, swap, bypassed) = (
        track.phase_inverted,
        track.swap_stereo,
        track.effects_bypassed,
    );
    let toggle = |id, on, hint, field| tool_toggle(id, on, hint, index, field, tab_stop, cx);
    let fx_color = if bypassed {
        colors.led_off
    } else {
        colors.led_on
    };
    div()
        .h(px(TOOLS_ROW_HEIGHT))
        .flex_none()
        .mt(px(GROUP_GAP))
        .flex()
        .items_center()
        .gap(px(TOOL_GAP))
        .child(
            toggle(
                "phase",
                phase,
                if phase { PHASE_ON_HINT } else { PHASE_HINT },
                Field::PhaseInverted(!phase),
            )
            .child(PHASE_GLYPH),
        )
        .child(
            toggle(
                "swap",
                swap,
                if swap { SWAP_ON_HINT } else { SWAP_HINT },
                Field::SwapStereo(!swap),
            )
            .child(SWAP_GLYPH),
        )
        .child(
            toggle(
                "fx",
                false,
                if bypassed {
                    FX_BYPASSED_HINT
                } else {
                    FX_ON_HINT
                },
                Field::EffectsBypassed(!bypassed),
            )
            .child(
                FlGlyph::new(FlIcon::FxSlot)
                    .size(px(TOOL_GLYPH_SIZE))
                    .color(fx_color),
            ),
        )
}

/// The input pair after `input`: none, then each pair up to the last, then
/// none again.
fn next_input(input: Option<u8>) -> Option<u8> {
    match input {
        None => Some(0),
        Some(pair) if pair + 1 < INPUT_PAIRS => Some(pair + 1),
        Some(_) => None,
    }
}

fn next_monitor(mode: MonitorMode) -> MonitorMode {
    match mode {
        MonitorMode::Off => MonitorMode::On,
        MonitorMode::On => MonitorMode::Auto,
        MonitorMode::Auto => MonitorMode::Off,
    }
}

/// Record arm, input pair, monitoring and dry or wet takes, for inserts.
/// Master has none.
fn record_row(
    index: MixerTrackIndex,
    track: &MixerTrack,
    tab_stop: bool,
    cx: &App,
) -> impl IntoElement + use<> {
    let row = div()
        .h(px(TOOLS_ROW_HEIGHT))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(RECORD_GAP))
        .debug_selector(move || format!("mixer-record-{index}", index = index.0));
    if index == MixerTrackIndex::MASTER {
        return row;
    }
    let toggle = |id, on, hint, field| {
        tool_toggle(id, on, hint, index, field, tab_stop, cx).size(px(RECORD_SIZE))
    };
    let input = match track.input {
        Some(pair) => format!("{}", u16::from(pair) * 2 + 1),
        None => INPUT_NONE_GLYPH.to_owned(),
    };
    let monitor = match track.monitor {
        MonitorMode::Off | MonitorMode::On => MONITOR_GLYPH,
        MonitorMode::Auto => MONITOR_AUTO_GLYPH,
    };
    row.child(
        toggle(
            "arm",
            track.armed,
            if track.armed { ARM_ON_HINT } else { ARM_HINT },
            Field::Armed(!track.armed),
        )
        .child(ARM_GLYPH),
    )
    .child(
        toggle(
            "input",
            track.input.is_some(),
            INPUT_HINT,
            Field::Input(next_input(track.input)),
        )
        .child(input),
    )
    .child(
        toggle(
            "monitor",
            track.monitor != MonitorMode::Off,
            match track.monitor {
                MonitorMode::Off => MONITOR_OFF_HINT,
                MonitorMode::On => MONITOR_ON_HINT,
                MonitorMode::Auto => MONITOR_AUTO_HINT,
            },
            Field::Monitor(next_monitor(track.monitor)),
        )
        .child(monitor),
    )
    .child(
        toggle(
            "record-wet",
            track.record_wet,
            if track.record_wet {
                RECORD_WET_HINT
            } else {
                RECORD_DRY_HINT
            },
            Field::RecordWet(!track.record_wet),
        )
        .child(RECORD_WET_GLYPH),
    )
}

/// Round green LED: click mutes, right-click or Ctrl/Alt+click solos,
/// Ctrl+right-click unmutes every track. A solo adds a ring.
fn mute_led(
    index: MixerTrackIndex,
    track: &MixerTrack,
    tab_stop: bool,
    cx: &App,
) -> impl IntoElement + use<> {
    let colors = theme(cx).colors;
    let (muted, solo) = (track.muted, track.solo);
    let hint = if solo {
        SOLOED_HINT
    } else if muted {
        MUTED_HINT
    } else {
        UNMUTED_HINT
    };
    div()
        .id("mute")
        .size(px(MUTE_SIZE))
        .rounded_full()
        .border(px(if solo { SOLO_RING } else { 1.0 }))
        .border_color(if solo { colors.accent } else { colors.border })
        .bg(if muted { colors.led_off } else { colors.led_on })
        .cursor_pointer()
        .tip(hint)
        .control_when(tab_stop, Role::Switch, colors)
        .aria_toggled((!muted).into())
        .on_click(move |event, _, cx| {
            let modifiers = event.modifiers();
            if modifiers.secondary(cx) || modifiers.alt {
                apply_field(index, Field::Solo(!solo), cx);
            } else {
                apply_field(index, Field::Muted(!muted), cx);
            }
        })
        .on_mouse_down(MouseButton::Right, move |event, _, cx| {
            if event.modifiers.secondary(cx) {
                unmute_all(cx);
            } else {
                apply_field(index, Field::Solo(!solo), cx);
            }
            cx.stop_propagation();
        })
}

/// The upward arrow under the fader: toggles a send from the selected track
/// into this one. Hidden on the selected track and while master is selected.
fn send_switch(
    project: &Project,
    selected: MixerTrackIndex,
    index: MixerTrackIndex,
    tab_stop: bool,
    cx: &App,
) -> Option<AnyElement> {
    if selected == index || selected == MixerTrackIndex::MASTER {
        return None;
    }
    let state = send_target(project, selected, index)?;
    let sidechain = sidechain_send(project, selected, index);
    let colors = theme(cx).colors;
    let hint = match state {
        SendTarget::Existing if sidechain => SIDECHAIN_HINT.to_owned(),
        SendTarget::Existing => incoming_send(project, selected, index).map_or_else(
            || SENDING_HINT.to_owned(),
            |level| {
                format!(
                    "{SENDING_HINT} {}",
                    labeled(SEND_LEVEL_LABEL, &format_db(level))
                )
            },
        ),
        SendTarget::Available => SEND_HINT.to_owned(),
        SendTarget::Blocked => SEND_BLOCKED_HINT.to_owned(),
    };
    Some(
        div()
            .id("send")
            .size(px(SEND_SIZE))
            .rounded(px(SEND_CORNER))
            .flex()
            .items_center()
            .justify_center()
            .bg(if state == SendTarget::Existing && !sidechain {
                colors.accent
            } else {
                colors.tool_face
            })
            .when(sidechain, |send| {
                send.border_1().border_color(colors.accent)
            })
            .when(state == SendTarget::Blocked, |send| {
                send.opacity(BLOCKED_OPACITY)
            })
            .when(state != SendTarget::Blocked, |send| send.cursor_pointer())
            .tip(hint)
            .control_when(tab_stop, Role::Switch, colors)
            .aria_toggled((state == SendTarget::Existing).into())
            .on_click(move |_, _, cx| match state {
                SendTarget::Available => set_send(selected, index, DEFAULT_MIXER_SEND_LEVEL, cx),
                SendTarget::Existing => remove_send(selected, index, cx),
                SendTarget::Blocked => {}
            })
            .child(send_arrow(if state == SendTarget::Existing && !sidechain {
                colors.accent_ink
            } else {
                colors.text
            }))
            .context_menu(move |menu, _, _| {
                menu.item(
                    PopupMenuItem::new(SIDECHAIN_LABEL)
                        .checked(sidechain)
                        .disabled(state == SendTarget::Blocked)
                        .on_click(move |_, _, cx| set_sidechain(selected, index, !sidechain, cx)),
                )
            })
            .into_any_element(),
    )
}

/// Upward arrowhead painted inside the send switch.
fn send_arrow(color: gpui::Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let inset = px(SEND_ARROW_INSET);
            let (left, right) = (bounds.left() + inset, bounds.right() - inset);
            let (top, bottom) = (bounds.top() + inset, bounds.bottom() - inset);
            let mut arrow = PathBuilder::fill();
            arrow.add_polygon(
                &[
                    point((left + right) / 2.0, top),
                    point(right, bottom),
                    point(left, bottom),
                ],
                true,
            );
            if let Ok(arrow) = arrow.build() {
                window.paint_path(arrow, color);
            }
        },
    )
    .size_full()
}

/// The output picker of the track inspector.
pub(super) fn route_control(
    index: MixerTrackIndex,
    target: MixerTrackIndex,
    target_name: &str,
) -> impl IntoElement {
    let master = index == MixerTrackIndex::MASTER;
    studio_ui::button("route")
        .xsmall()
        .w_full()
        .label(if master {
            MASTER_OUTPUT.to_owned()
        } else {
            route_label(target, target_name)
        })
        .tip(if master { MASTER_OUTPUT } else { ROUTE_HINT })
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

/// The picker label: the target's name, as FL names the output, or its
/// number when the name is empty.
fn route_label(target: MixerTrackIndex, name: &str) -> String {
    if name.is_empty() {
        format!("{ROUTE_PREFIX} {}", target.0)
    } else {
        name.to_owned()
    }
}

pub(super) fn route(index: MixerTrackIndex, destination: MixerTrackIndex, cx: &mut App) {
    let project = AppState::global(cx).project.read(cx).project();
    if can_route(project, index, destination) {
        apply_field(index, Field::RouteTo(destination), cx);
    }
}

pub(super) fn can_route(
    project: &Project,
    source: MixerTrackIndex,
    destination: MixerTrackIndex,
) -> bool {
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
        project.mixer.tracks[4]
            .sends
            .push(studio_core::MixerSend::audio(source, 1.0));
        assert!(!can_route(&project, source, MixerTrackIndex(4)));
    }

    #[test]
    fn route_label_names_the_target() {
        assert_eq!(route_label(MixerTrackIndex::MASTER, "Master"), "Master");
    }

    #[test]
    fn input_and_monitor_switches_cycle_through_every_choice() {
        let mut input = None;
        let mut seen = Vec::new();
        for _ in 0..=INPUT_PAIRS {
            input = next_input(input);
            seen.push(input);
        }
        assert_eq!(seen.first(), Some(&Some(0)));
        assert_eq!(seen.last(), Some(&None));
        let modes = [MonitorMode::Off, MonitorMode::On, MonitorMode::Auto];
        for (index, mode) in modes.iter().enumerate() {
            assert_eq!(next_monitor(*mode), modes[(index + 1) % modes.len()]);
        }
        assert_eq!(route_label(MixerTrackIndex(3), ""), "To 3");
    }
}
