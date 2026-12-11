//! Rack row controls and activity LEDs.

use gpui::component::input::{Input, InputEvent, InputState};
use gpui::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui::component::tooltip::Tooltip;
use gpui::{
    App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _, px,
};
use studio_core::config::{CHANNEL_VOLUME_MAX, DEFAULT_CHANNEL_VOLUME, MAX_MIXER_TRACKS};
use studio_core::{
    AutomationTarget, Channel, ChannelAutomation, ChannelField, ChannelId, ChannelKind,
    ChannelParam, Edit, EngineCommand, MixerTrackIndex, ProcessorKey,
};
use studio_state::{AppState, DraggedSample, EngineBridge, EngineEvent};
use studio_ui::{FlGlyph, FlIcon, Knob, Lcd, LcdSize, format_db, format_pan, theme};

use super::config::*;
use super::step_grid::StepGrid;
use super::types::{ChannelRack, apply, pan, root_key, select, volume};
use crate::automation_menu::{CREATE_AUTOMATION, CREATE_PITCH_AUTOMATION, automation_action};
use crate::param_editor::ParamEditor;

#[path = "sample_drop.rs"]
mod sample_drop;
pub(crate) use sample_drop::assign_sample;
use sample_drop::load_into_sampler;

pub(super) struct RowViews {
    led: Entity<ActivityLed>,
    grid: Entity<StepGrid>,
}

impl ChannelRack {
    pub(super) fn render_channel(
        &mut self,
        channel: Channel,
        index: usize,
        steps: u32,
        engine: &Entity<EngineBridge>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let id = channel.id;
        let rack = cx.weak_entity();
        let views = self.views.entry(id).or_insert_with(|| RowViews {
            led: cx.new(|cx| ActivityLed::new(index, engine, cx)),
            grid: cx.new(|_| StepGrid::new(rack, id)),
        });
        if views.led.read(cx).index != index {
            views.led.update(cx, |led, cx| {
                led.index = index;
                led.update_level(engine, cx);
            });
        }
        let pattern = self.selection.0;
        let revision = self.grid_revision;
        let preview = self
            .gesture
            .as_ref()
            .filter(|gesture| gesture.channel == id)
            .map(|gesture| (gesture.steps.clone(), gesture.paint));
        let led = views.led.clone();
        let grid = views.grid.clone();
        if grid.read(cx).needs_update(revision, steps, &preview) {
            grid.update(cx, |grid, cx| {
                let project = AppState::global(cx).project.read(cx).project();
                let notes = project
                    .pattern(pattern)
                    .and_then(|pattern| pattern.lane(id))
                    .map_or(&[][..], |lane| lane.notes.as_slice());
                grid.sync(revision, steps, root_key(&channel.kind), notes, preview);
                cx.notify();
            });
        }
        let palette = *theme(cx);
        let colors = palette.colors;
        let height = palette.sizes.channel_row_height;
        let grid_style = div()
            .flex_none()
            .w(StepGrid::width(steps, palette.sizes.step_width))
            .h(palette.sizes.step_height)
            .style()
            .clone();
        let selected = self.selection.1.contains(&id);
        let name_color = studio_ui::Theme::project_color(channel.color);
        let soloed = !channel.muted && self.solo.as_ref().is_some_and(|solo| solo.channel == id);
        let mute_hint = if soloed {
            SOLOED_HINT
        } else if channel.muted {
            MUTED_HINT
        } else {
            UNMUTED_HINT
        };
        let mute = div()
            .id("mute")
            .flex_none()
            .size(px(MUTE_SIZE))
            .rounded_full()
            .border(px(if soloed { SOLO_RING } else { STEP_BORDER }))
            .border_color(if soloed { colors.accent } else { colors.border })
            .bg(if channel.muted {
                colors.led_off
            } else {
                colors.led_on
            })
            .cursor_pointer()
            .tooltip(move |window, cx| Tooltip::new(mute_hint).build(window, cx))
            .on_click(cx.listener(move |this, _, window, cx| {
                window.focus(&this.focus_handle, cx);
                this.mute_channel(id, cx);
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, _, window, cx| {
                    window.focus(&this.focus_handle, cx);
                    this.solo_index(index, cx);
                    cx.stop_propagation();
                }),
            );
        let track_name = AppState::global(cx)
            .project
            .read(cx)
            .project()
            .mixer_track(channel.mixer_track)
            .map(|track| track.name.clone())
            .unwrap_or_default();
        let route = Lcd::new("mixer-track", channel.mixer_track.0.to_string().into())
            .tooltip(format!(
                "{} {}: {track_name}. {ROUTE_HINT}",
                MIXER_TRACK, channel.mixer_track.0
            ))
            .min_chars(2)
            .size(LcdSize::Compact)
            .on_drag(move |delta, _, cx| change_route(id, delta, cx))
            .on_step(move |delta, _, cx| change_route(id, delta, cx));
        let glyph = type_glyph(&channel, colors.text);
        let name = div().w(px(NAME_WIDTH)).flex_none();
        let name = if let Some((_, input, _)) = self
            .rename
            .as_ref()
            .filter(|(renaming, ..)| *renaming == id)
        {
            name.child(Input::new(input))
        } else {
            let initial_name = channel.name.clone();
            let rack = cx.entity().downgrade();
            name.child(
                div()
                    .id("name")
                    .debug_selector(move || format!("rack-name-{index}"))
                    .w_full()
                    .min_w_0()
                    .h(px(NAME_HEIGHT))
                    .px(px(GAP))
                    .flex()
                    .items_center()
                    .gap(px(GAP))
                    .text_sm()
                    .rounded(px(NAME_CORNER))
                    .border_1()
                    .border_color(colors.border)
                    .bg(name_color)
                    .when(channel.muted, |name| name.opacity(MUTED_OPACITY))
                    .cursor_pointer()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_center()
                            .child(channel.name),
                    )
                    .child(glyph)
                    .tooltip(|window, cx| Tooltip::new(NAME_HINT).build(window, cx))
                    .on_click(
                        cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                            this.select_channel(id, event.modifiers().secondary(cx), cx);
                            window.focus(&this.focus_handle, cx);
                        }),
                    )
                    .context_menu(move |menu, _, _| {
                        let rename = rack.clone();
                        let name = initial_name.clone();
                        menu.item(
                            PopupMenuItem::new(MENU_PIANO_ROLL).on_click(move |_, _, cx| {
                                let workspace = AppState::global(cx).workspace.clone();
                                workspace
                                    .update(cx, |state, cx| state.open_piano_roll(None, id, cx));
                            }),
                        )
                        .item(
                            PopupMenuItem::new(MENU_RENAME).on_click(move |_, window, cx| {
                                let _ = rename.update(cx, |rack, cx| {
                                    rack.start_rename(id, &name, window, cx);
                                });
                            }),
                        )
                    }),
            )
        };

        div()
            .id(("rack-channel", id.0 as usize))
            .flex()
            .items_center()
            .gap(px(GAP))
            .h(height)
            .px(px(PADDING))
            .bg(if selected {
                colors.selection
            } else {
                colors.panel
            })
            .on_drop(
                cx.listener(move |this, sample: &DraggedSample, window, cx| {
                    window.focus(&this.focus_handle, cx);
                    if !load_into_sampler(id, &sample.path, cx) {
                        assign_sample(Some(id), sample.path.clone(), sample.name.clone(), cx);
                    }
                    cx.stop_propagation();
                }),
            )
            .child(mute)
            .child(knob(
                id,
                &channel.kind,
                ChannelParam::Pan,
                (pan(channel.pan) + 1.0) / 2.0,
            ))
            .child(knob(
                id,
                &channel.kind,
                ChannelParam::Volume,
                volume(channel.volume) / CHANNEL_VOLUME_MAX,
            ))
            .child(route)
            .child(name)
            .child(select_led(id, selected, led, colors, cx))
            .child(
                div()
                    .flex_none()
                    .debug_selector(move || format!("rack-grid-{index}"))
                    .child(grid.cached(grid_style)),
            )
    }

    fn select_channel(&mut self, id: ChannelId, extend: bool, cx: &mut Context<Self>) {
        let mut channels = if extend {
            self.selection.1.clone()
        } else {
            Default::default()
        };
        if let Some(index) = channels.iter().position(|channel| *channel == id) {
            channels.remove(index);
        } else {
            channels.push(id);
        }
        select(channels, cx);
    }

    fn start_rename(
        &mut self,
        id: ChannelId,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = cx.new(|cx| {
            let mut input = InputState::new(window, cx);
            input.set_value(name.to_owned(), window, cx);
            input.select_all(window, cx);
            input.focus(window, cx);
            input
        });
        let subscription = cx.subscribe_in(&input, window, |this, input, event, window, cx| {
            if matches!(event, InputEvent::Blur | InputEvent::PressEnter { .. })
                && let Some((id, _, _)) = this.rename.take()
            {
                let value = input.read(cx).value();
                let name = value.trim();
                let channel = AppState::global(cx).project.read(cx).project().channel(id);
                if !name.is_empty() && channel.is_some_and(|channel| channel.name != name) {
                    apply(
                        Edit::SetChannel {
                            id,
                            field: ChannelField::Name(name.to_owned()),
                        },
                        cx,
                    );
                }
                if matches!(event, InputEvent::PressEnter { .. }) {
                    window.focus(&this.focus_handle, cx);
                }
                cx.notify();
            }
        });
        self.rename = Some((id, input, subscription));
        cx.notify();
    }
}

struct KnobSpec {
    param: ChannelParam,
    label: &'static str,
    default_value: f32,
    bipolar: bool,
    value: fn(f32) -> f32,
    text: fn(f32) -> String,
    field: fn(f32) -> ChannelField,
}

/// The small type glyph at the right of the channel button. On an
/// instrument it also opens the parameter editor.
fn type_glyph(channel: &Channel, color: gpui::Hsla) -> gpui::AnyElement {
    let icon = match channel.kind {
        ChannelKind::Instrument { .. } => FlIcon::PianoRoll,
        ChannelKind::Sampler { .. } | ChannelKind::AudioClip { .. } => FlIcon::Sample,
    };
    let glyph = FlGlyph::new(icon).size(px(TYPE_GLYPH_SIZE)).color(color);
    if !matches!(channel.kind, ChannelKind::Instrument { .. }) {
        return glyph.into_any_element();
    }
    let (id, title) = (channel.id, channel.name.clone());
    div()
        .id("edit")
        .flex_none()
        .tooltip(|window, cx| Tooltip::new(EDIT_INSTRUMENT).build(window, cx))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, window, cx| {
            ParamEditor::open(ProcessorKey::Channel(id), title.clone(), window, cx);
            cx.stop_propagation();
        })
        .child(glyph)
        .into_any_element()
}

/// The channel selector: green outline when selected, inner light flashes on
/// activity.
fn select_led(
    id: ChannelId,
    selected: bool,
    activity: Entity<ActivityLed>,
    colors: studio_ui::ThemeColors,
    cx: &mut Context<ChannelRack>,
) -> impl IntoElement + use<> {
    div()
        .id("select")
        .flex_none()
        .w(px(SELECT_WIDTH))
        .h(px(SELECT_HEIGHT))
        .p(px(SELECT_INSET))
        .rounded(px(SELECT_CORNER))
        .border_1()
        .border_color(if selected {
            colors.led_on
        } else {
            colors.border
        })
        .cursor_pointer()
        .tooltip(|window, cx| Tooltip::new(SELECT_HINT).build(window, cx))
        .on_click(
            cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                window.focus(&this.focus_handle, cx);
                this.select_channel(id, event.modifiers().secondary(cx), cx);
            }),
        )
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, _, window, cx| {
                window.focus(&this.focus_handle, cx);
                this.select_channel(id, true, cx);
                cx.stop_propagation();
            }),
        )
        .child(activity)
}

fn knob_automation(
    kind: &ChannelKind,
    param: ChannelParam,
) -> [Option<(&'static str, ChannelAutomation)>; 2] {
    match param {
        ChannelParam::Pan => [Some((CREATE_AUTOMATION, ChannelAutomation::Pan)), None],
        _ => [
            Some((CREATE_AUTOMATION, ChannelAutomation::Volume)),
            (!matches!(kind, ChannelKind::Instrument { .. }))
                .then_some((CREATE_PITCH_AUTOMATION, ChannelAutomation::Pitch)),
        ],
    }
}

fn knob(id: ChannelId, kind: &ChannelKind, param: ChannelParam, value: f32) -> Knob {
    let spec = match param {
        ChannelParam::Pan => KnobSpec {
            param,
            label: PAN,
            default_value: 0.5,
            bipolar: true,
            value: |normalized| pan(normalized * 2.0 - 1.0),
            text: format_pan,
            field: ChannelField::Pan,
        },
        _ => KnobSpec {
            param,
            label: VOLUME,
            default_value: DEFAULT_CHANNEL_VOLUME / CHANNEL_VOLUME_MAX,
            bipolar: false,
            value: |normalized| volume(normalized * CHANNEL_VOLUME_MAX),
            text: format_db,
            field: ChannelField::Volume,
        },
    };
    let param = spec.param;
    let convert = spec.value;
    let text = spec.text;
    let field = spec.field;
    let mut knob = Knob::new(spec.label, value);
    for (label, param) in knob_automation(kind, param).into_iter().flatten() {
        knob = knob.context_action(automation_action(
            label,
            AutomationTarget::Channel { channel: id, param },
        ));
    }
    knob.label(spec.label.into())
        .value_text(move |normalized| text(convert(normalized)).into())
        .default_value(spec.default_value)
        .bipolar(spec.bipolar)
        .on_change(move |normalized, _, cx| {
            let app = AppState::global(cx);
            let Some(index) = app.project.read(cx).project().channel_index(id) else {
                return;
            };
            let engine = app.engine.clone();
            engine.update(cx, |engine, _| {
                engine.send(EngineCommand::SetChannelParam {
                    channel: index as u32,
                    param,
                    value: convert(normalized),
                })
            });
        })
        .on_commit(move |normalized, _, cx| {
            if AppState::global(cx)
                .project
                .read(cx)
                .project()
                .channel(id)
                .is_some()
            {
                apply(
                    Edit::SetChannel {
                        id,
                        field: field(convert(normalized)),
                    },
                    cx,
                );
            }
        })
}

fn change_route(id: ChannelId, delta: i32, cx: &mut App) {
    let song = AppState::global(cx).project.read(cx).project();
    let Some(channel) = song.channel(id) else {
        return;
    };
    let max = song
        .mixer
        .tracks
        .len()
        .min(MAX_MIXER_TRACKS)
        .saturating_sub(1) as i32;
    let track = i32::from(channel.mixer_track.0)
        .saturating_add(delta)
        .clamp(0, max) as u16;
    if track != channel.mixer_track.0 {
        apply(
            Edit::SetChannel {
                id,
                field: ChannelField::MixerTrack(MixerTrackIndex(track)),
            },
            cx,
        );
    }
}

struct ActivityLed {
    index: usize,
    active: bool,
    _subscription: gpui::Subscription,
}

impl ActivityLed {
    fn new(index: usize, engine: &Entity<EngineBridge>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.subscribe(engine, |this, engine, event, cx| {
            if *event == EngineEvent::MetersUpdated {
                this.update_level(&engine, cx);
            }
        });
        Self {
            index,
            active: false,
            _subscription: subscription,
        }
    }

    fn update_level(&mut self, engine: &Entity<EngineBridge>, cx: &mut Context<Self>) {
        let active = engine
            .read(cx)
            .state()
            .channel_activity
            .get(self.index)
            .is_some_and(|level| *level > LED_THRESHOLD);
        if active != self.active {
            self.active = active;
            cx.notify();
        }
    }
}

impl Render for ActivityLed {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme(cx).colors;
        div()
            .size_full()
            .rounded(px(SELECT_CORNER - SELECT_INSET / 2.0))
            .bg(if self.active {
                colors.led_on
            } else {
                colors.led_off
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_plugin::{ProcessorConfig, ProcessorId, builtin};

    #[test]
    fn instrument_rows_omit_pitch_automation() {
        let sampler = ChannelKind::Sampler {
            sample: None,
            root_key: 60,
        };
        let instrument = ChannelKind::Instrument {
            processor: ProcessorConfig::new(ProcessorId::new(builtin::SYNTH_ID)),
        };
        assert_eq!(
            knob_automation(&sampler, ChannelParam::Volume),
            [
                Some((CREATE_AUTOMATION, ChannelAutomation::Volume)),
                Some((CREATE_PITCH_AUTOMATION, ChannelAutomation::Pitch)),
            ]
        );
        assert_eq!(
            knob_automation(&instrument, ChannelParam::Volume),
            [Some((CREATE_AUTOMATION, ChannelAutomation::Volume)), None]
        );
        assert_eq!(
            knob_automation(&instrument, ChannelParam::Pan),
            [Some((CREATE_AUTOMATION, ChannelAutomation::Pan)), None]
        );
    }
}
