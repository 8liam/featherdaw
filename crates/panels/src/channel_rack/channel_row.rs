//! Rack row controls and activity LEDs.

use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::input::{Input, InputEvent, InputState};
use gpui::component::tooltip::Tooltip;
use gpui::component::{IconName, Sizable as _};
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
use studio_plugin::{ProcessorConfig, ProcessorState};
use studio_state::{AppState, DraggedSample, EngineBridge, EngineEvent};
use studio_ui::{Knob, Lcd, format_db, format_pan, theme};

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
                colors.muted
            } else {
                colors.step_on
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
            .on_drag(move |delta, _, cx| change_route(id, delta, cx))
            .on_step(move |delta, _, cx| change_route(id, delta, cx));
        let edit = edit_button(&channel);
        let name = div().w(px(NAME_WIDTH)).flex_none();
        let name = if let Some((_, input, _)) = self
            .rename
            .as_ref()
            .filter(|(renaming, ..)| *renaming == id)
        {
            name.child(Input::new(input))
        } else {
            let initial_name = channel.name.clone();
            name.child(
                div()
                    .id("name")
                    .w_full()
                    .min_w_0()
                    .px(px(GAP))
                    .truncate()
                    .text_sm()
                    .rounded_sm()
                    .border_1()
                    .border_color(if selected {
                        colors.accent
                    } else {
                        colors.border
                    })
                    .bg(name_color)
                    .when(channel.muted, |name| name.opacity(MUTED_OPACITY))
                    .cursor_pointer()
                    .child(channel.name)
                    .on_click(
                        cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                            this.select_channel(id, event.modifiers().secondary(cx), cx);
                            if event.click_count() == 2 {
                                this.start_rename(id, &initial_name, window, cx);
                            } else {
                                window.focus(&this.focus_handle, cx);
                            }
                        }),
                    ),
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
            .child(led)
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
            .child(edit)
            .child(name)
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

/// The parts of `channel` a rack row shows. Rows never read a processor's
/// saved state, which can hold megabytes of plugin data, so it is left out
/// rather than copied on every render.
pub(super) fn row_channel(channel: &Channel) -> Channel {
    let kind = match &channel.kind {
        ChannelKind::Instrument { processor } => ChannelKind::Instrument {
            processor: ProcessorConfig {
                processor: processor.processor.clone(),
                state: ProcessorState::default(),
            },
        },
        kind => kind.clone(),
    };
    Channel {
        id: channel.id,
        name: channel.name.clone(),
        color: channel.color,
        kind,
        volume: channel.volume,
        pan: channel.pan,
        muted: channel.muted,
        mixer_track: channel.mixer_track,
    }
}

/// Opens the parameter editor of an instrument channel. Other kinds keep
/// the space so the rows line up.
fn edit_button(channel: &Channel) -> impl IntoElement + use<> {
    let slot = div().flex_none().w(px(EDIT_SIZE));
    if !matches!(channel.kind, ChannelKind::Instrument { .. }) {
        return slot;
    }
    let (id, title) = (channel.id, channel.name.clone());
    slot.child(
        Button::new("edit")
            .xsmall()
            .ghost()
            .icon(IconName::Settings2)
            .tooltip(EDIT_INSTRUMENT)
            .on_click(move |_, window, cx| {
                ParamEditor::open(ProcessorKey::Channel(id), title.clone(), window, cx);
            }),
    )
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
            .size(px(LED_SIZE))
            .flex_none()
            .rounded_full()
            .bg(if self.active {
                colors.meter_low
            } else {
                colors.muted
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
