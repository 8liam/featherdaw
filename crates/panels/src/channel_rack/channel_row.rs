//! Rack row controls and activity LEDs.

use gpui::component::input::{Input, InputEvent, InputState};
use gpui::component::menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem};
use studio_ui::TooltipExt as _;

use gpui::{
    App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, Render, Role, StatefulInteractiveElement as _, StyleRefinement,
    Styled as _, Window, div, prelude::FluentBuilder as _, px, size,
};
use studio_core::config::{CHANNEL_VOLUME_MAX, DEFAULT_CHANNEL_VOLUME, MAX_MIXER_TRACKS};
use studio_core::rack::channel_steps;
use studio_core::{
    AutomationTarget, Channel, ChannelAutomation, ChannelField, ChannelId, ChannelKind,
    ChannelParam, Edit, EngineCommand, MixerTrackIndex, ProcessorKey,
};
use studio_plugin::{ProcessorConfig, ProcessorState};
use studio_state::{AppState, DraggedSample, EngineBridge, EngineEvent};
use studio_ui::{
    ControlExt as _, FlGlyph, FlIcon, Knob, KnobSize, Lcd, LcdSize, focus_after_click, format_db,
    format_pan, theme,
};

use super::channel_menu::channel_menu;
use super::config::*;
use super::settings::open_channel_settings;
use super::step_grid::StepGrid;
use super::types::{ChannelRack, apply, pan, root_key, select, volume};
use crate::automation_menu::{
    CREATE_AUTOMATION, CREATE_PITCH_AUTOMATION, automation_action, link_action,
};
use crate::plugin_sandbox::crash_badge;

#[path = "sample_drop.rs"]
mod sample_drop;
pub(crate) use sample_drop::{SampleTarget, assign_sample};
use sample_drop::{load_into_kit, load_into_sampler};

pub(super) struct RowViews {
    led: Entity<ActivityLed>,
    grid: Entity<StepGrid>,
    knobs: Entity<RowKnobs>,
}

/// The pan and volume knobs of a row. A view of its own so that frames drawn
/// for the playhead and meters reuse the knob paths instead of painting them
/// again; it re-renders only when the values it shows change.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RowKnobs {
    id: ChannelId,
    kind: ChannelKind,
    pan: f32,
    volume: f32,
    /// On a selected row, whose controls Tab reaches.
    selected: bool,
}

impl RowKnobs {
    pub(super) fn of(channel: &Channel, selected: bool) -> Self {
        Self {
            id: channel.id,
            kind: channel.kind.clone(),
            pan: (pan(channel.pan) + 1.0) / 2.0,
            volume: volume(channel.volume) / CHANNEL_VOLUME_MAX,
            selected,
        }
    }
}

impl Render for RowKnobs {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .items_center()
            .gap(px(KNOB_GAP))
            .child(knob(self.id, &self.kind, ChannelParam::Pan, self.pan).tab_stop(self.selected))
            .child(
                knob(self.id, &self.kind, ChannelParam::Volume, self.volume)
                    .tab_stop(self.selected),
            )
    }
}

impl ChannelRack {
    /// What the cached knob view of `id` shows.
    #[cfg(test)]
    pub(super) fn shown_knobs(&self, id: ChannelId, cx: &App) -> Option<RowKnobs> {
        Some(self.views.get(&id)?.knobs.read(cx).clone())
    }

    pub(super) fn render_channel(
        &mut self,
        channel: Channel,
        index: usize,
        steps: u32,
        engine: &Entity<EngineBridge>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let id = channel.id;
        let selected = self.selection.1.contains(&id);
        let rack = cx.weak_entity();
        let views = self.views.entry(id).or_insert_with(|| RowViews {
            led: cx.new(|cx| ActivityLed::new(index, engine, cx)),
            grid: cx.new(|_| StepGrid::new(rack, id)),
            knobs: cx.new(|_| RowKnobs::of(&channel, selected)),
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
        let cursor = self
            .step_cursor
            .filter(|_| self.selection.1.first() == Some(&id));
        let led = views.led.clone();
        let grid = views.grid.clone();
        let knobs = views.knobs.clone();
        let shown = RowKnobs::of(&channel, selected);
        if *knobs.read(cx) != shown {
            knobs.update(cx, |knobs, cx| {
                *knobs = shown;
                cx.notify();
            });
        }
        let counts = (steps, channel_steps(&channel, steps));
        if grid
            .read(cx)
            .needs_update(revision, counts, &preview, cursor)
        {
            grid.update(cx, |grid, cx| {
                let project = AppState::global(cx).project.read(cx).project();
                let notes = project
                    .pattern(pattern)
                    .and_then(|pattern| pattern.lane(id))
                    .map_or(&[][..], |lane| lane.notes.as_slice());
                grid.sync(revision, counts, notes, preview, cursor);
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
        let row_name = channel.name.clone();
        let mut name_color = studio_ui::Theme::project_color(channel.color);
        name_color.l = name_color.l.max(NAME_LIGHTNESS);
        let name_ink = colors.ink_on(name_color);
        let soloed = !channel.muted && self.solo.as_ref().is_some_and(|solo| solo.channel == id);
        let locked = channel.mute_locked;
        let mute_hint = if soloed {
            SOLOED_HINT
        } else if channel.muted {
            MUTED_HINT
        } else {
            UNMUTED_HINT
        };
        let mute = div()
            .id("mute")
            .debug_selector(move || format!("rack-mute-{index}"))
            .flex_none()
            .size(px(MUTE_SIZE))
            .rounded_full()
            .border(px(if soloed || locked {
                SOLO_RING
            } else {
                LINE_WIDTH
            }))
            .border_color(match (soloed, locked) {
                (true, _) => colors.accent,
                (false, true) => colors.text,
                (false, false) => colors.border,
            })
            .bg(if channel.muted {
                colors.led_off
            } else {
                colors.led_on
            })
            .cursor_pointer()
            .tip(mute_hint)
            .control_when(selected, Role::Switch, colors)
            .aria_toggled((!channel.muted).into())
            .on_click(
                cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                    focus_after_click(event, &this.focus_handle, window, cx);
                    // FL: Ctrl+click or Alt+click solos, Shift+click locks.
                    let modifiers = event.modifiers();
                    if modifiers.secondary(cx) || modifiers.alt {
                        this.solo_index(index, cx);
                    } else if modifiers.shift {
                        this.lock_mute(id, cx);
                    } else {
                        this.mute_channel(id, cx);
                    }
                }),
            )
            .context_menu({
                let rack = cx.entity().downgrade();
                move |menu, _, _| mute_menu(menu, rack.clone(), id, index, locked)
            });
        let track_name = AppState::global(cx)
            .project
            .read(cx)
            .project()
            .mixer_track(channel.mixer_track)
            .map(|track| track.name.clone())
            .unwrap_or_default();
        let route = Lcd::new("mixer-track", channel.mixer_track.0.to_string().into())
            .tip(format!(
                "{} {}: {track_name}",
                MIXER_TRACK, channel.mixer_track.0
            ))
            .tab_stop(selected)
            .size(LcdSize::Compact)
            .face(size(px(TRACK_WIDTH), px(TRACK_HEIGHT)))
            .on_drag(move |delta, _, cx| change_route(id, delta, cx))
            .on_step(move |delta, _, cx| change_route(id, delta, cx));
        let glyph = type_glyph(&channel, name_ink);
        let name = div().ml(px(NAME_GAP)).w(px(NAME_WIDTH)).flex_none();
        let name = if let Some((_, input, _)) = self
            .rename
            .as_ref()
            .filter(|(renaming, ..)| *renaming == id)
        {
            // FL's name dialog: F2 picks a random color, F3 the last one used.
            name.child(
                div()
                    .on_key_down(cx.listener(move |this, event: &gpui::KeyDownEvent, _, cx| {
                        match event.keystroke.key.as_str() {
                            RENAME_RANDOM_COLOR_KEY => this.random_color_on(id, cx),
                            RENAME_LAST_COLOR_KEY => {
                                if let Some(color) = this.last_color {
                                    this.color_on(id, color, cx);
                                }
                            }
                            _ => return,
                        }
                        cx.stop_propagation();
                    }))
                    .child(Input::new(input).h(px(NAME_HEIGHT))),
            )
        } else {
            let initial_name = channel.name.clone();
            let spoken_name = channel.name.clone();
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
                    .text_size(px(NAME_TEXT))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .rounded(px(NAME_CORNER))
                    .bg(name_color)
                    .text_color(name_ink)
                    .when(channel.muted, |name| name.opacity(MUTED_OPACITY))
                    .cursor_pointer()
                    .child(glyph)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_center()
                            .child(channel.name),
                    )
                    .children(crash_badge(ProcessorKey::Channel(id), cx))
                    .tip(NAME_HINT)
                    .control_when(selected, Role::Button, colors)
                    .aria_label(spoken_name)
                    .aria_description(NAME_HINT)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                            if event.modifiers.secondary(cx) {
                                window.focus(&this.focus_handle, cx);
                                this.start_preview(id, cx);
                                cx.stop_propagation();
                            }
                        }),
                    )
                    .on_click(
                        cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                            focus_after_click(event, &this.focus_handle, window, cx);
                            // Ctrl+click previews on mouse down instead.
                            if event.modifiers().secondary(cx) {
                                return;
                            }
                            this.select_channel(id, false, cx);
                            open_channel_settings(id, window, cx);
                        }),
                    )
                    .context_menu(move |menu, window, cx| {
                        channel_menu(menu, rack.clone(), id, initial_name.clone(), window, cx)
                    }),
            )
        };
        let grid_cell = div()
            .flex_none()
            .h(height)
            .flex()
            .items_center()
            .debug_selector(move || format!("rack-grid-{index}"))
            .child(grid.cached(grid_style));
        let graph = (self.graph.visible && self.selection.1.first() == Some(&id))
            .then(|| self.graph_lane(id, steps, cx));
        let controls = div()
            .flex()
            .flex_none()
            .items_center()
            .w(px(STEPS_LEFT))
            .pl(px(ROW_PADDING))
            .h(height)
            .child(mute)
            .child(
                knobs.cached(
                    StyleRefinement::default()
                        .flex_none()
                        .ml(px(KNOBS_GAP))
                        .w(px(KNOB_SIZE * 2.0 + KNOB_GAP))
                        .h(height),
                ),
            )
            .child(div().flex_none().ml(px(TRACK_GAP)).child(route))
            .child(name)
            .child(
                div()
                    .debug_selector(move || format!("rack-select-{index}"))
                    .ml(px(SELECT_GAP))
                    .child(select_led(id, selected, led, colors, cx)),
            );

        let row = div()
            .id(("rack-channel", id.0 as usize))
            .role(Role::Group)
            .aria_label(row_name);
        let row = if selected { self.reveal.item(row) } else { row };
        row.flex()
            .items_start()
            .w_full()
            .bg(if selected {
                colors.selected
            } else {
                colors.panel
            })
            .on_drop(
                cx.listener(move |this, sample: &DraggedSample, window, cx| {
                    window.focus(&this.focus_handle, cx);
                    if !load_into_sampler(id, &sample.path, cx)
                        && !load_into_kit(id, &sample.path, cx)
                    {
                        assign_sample(
                            SampleTarget::Channel(id),
                            sample.path.clone(),
                            sample.name.clone(),
                            cx,
                        );
                    }
                    cx.stop_propagation();
                }),
            )
            .child(controls)
            .child(
                // Every row shares the scroll position, so the steps move
                // under the controls as one grid.
                div()
                    .id("steps")
                    .flex_1()
                    .min_w_0()
                    .mr(px(STEPS_RIGHT))
                    .flex()
                    .overflow_x_scroll()
                    .restrict_scroll_to_axis()
                    .track_scroll(&self.steps_scroll)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_none()
                            .pl(px(STEPS_PADDING))
                            .child(grid_cell)
                            .children(graph),
                    ),
            )
    }

    /// Ctrl+click on a channel button: sound the channel at its root key
    /// until the mouse is released.
    fn start_preview(&mut self, id: ChannelId, cx: &mut Context<Self>) {
        self.stop_preview(cx);
        let app = AppState::global(cx);
        let project = app.project.read(cx).project();
        let (Some(index), Some(channel)) = (project.channel_index(id), project.channel(id)) else {
            return;
        };
        let (Ok(channel_index), key) = (u32::try_from(index), root_key(&channel.kind)) else {
            return;
        };
        let engine = app.engine.clone();
        engine.update(cx, |engine, _| {
            engine.send(EngineCommand::NoteOn {
                channel: channel_index,
                key,
                velocity: STEP_VELOCITY,
            })
        });
        self.preview = Some((channel_index, key));
    }

    /// Ends a Ctrl+click preview.
    pub(super) fn stop_preview(&mut self, cx: &mut Context<Self>) {
        if let Some((channel, key)) = self.preview.take() {
            let engine = AppState::global(cx).engine.clone();
            engine.update(cx, |engine, _| {
                engine.send(EngineCommand::NoteOff { channel, key })
            });
        }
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

    /// FL: double-click a channel selector to select every channel.
    fn select_all(&mut self, cx: &mut Context<Self>) {
        let all = AppState::global(cx)
            .project
            .read(cx)
            .project()
            .channels
            .iter()
            .map(|channel| channel.id)
            .collect();
        select(all, cx);
    }

    pub(super) fn start_rename(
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
                sandbox: None,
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
        voice: channel.voice,
        icon: channel.icon,
        mute_locked: channel.mute_locked,
        loop_steps: channel.loop_steps,
        group: channel.group.clone(),
    }
}

/// The track-mode glyph at the left of the channel button: piano roll for
/// an instrument, waveform for a sampler or audio channel.
fn type_glyph(channel: &Channel, color: gpui::Hsla) -> FlGlyph {
    let icon = match (channel.icon, &channel.kind) {
        (Some(icon), _) => FlIcon::for_channel_icon(icon),
        (None, ChannelKind::Instrument { .. } | ChannelKind::Layer { .. }) => FlIcon::PianoRoll,
        (None, ChannelKind::Sampler { .. } | ChannelKind::AudioClip { .. }) => FlIcon::Sample,
    };
    FlGlyph::new(icon).size(px(TYPE_GLYPH_SIZE)).color(color)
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
        .tip(SELECT_HINT)
        .control_when(selected, Role::CheckBox, colors)
        .aria_toggled(selected.into())
        .on_click(
            cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                focus_after_click(event, &this.focus_handle, window, cx);
                if event.click_count() >= 2 {
                    this.select_all(cx);
                } else {
                    this.select_channel(id, event.modifiers().secondary(cx), cx);
                }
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

pub(super) fn knob(id: ChannelId, kind: &ChannelKind, param: ChannelParam, value: f32) -> Knob {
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
    let mut knob = Knob::new(spec.label, value).size(KnobSize::Compact);
    let mut linkable = None;
    for (label, param) in knob_automation(kind, param).into_iter().flatten() {
        let target = AutomationTarget::Channel { channel: id, param };
        linkable.get_or_insert(target);
        knob = knob.context_action(automation_action(label, target));
    }
    if let Some(target) = linkable {
        knob = knob.context_action(link_action(target));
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
                let value = convert(normalized);
                engine.send(EngineCommand::SetChannelParam {
                    channel: index as u32,
                    param,
                    value,
                });
                if let Some(target) = linkable {
                    engine.touch_automation(target, f64::from(value));
                }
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

pub(super) fn change_route(id: ChannelId, delta: i32, cx: &mut App) {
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

/// FL's mute LED right-click menu: solo, or unsolo, and the mute lock.
fn mute_menu(
    menu: PopupMenu,
    rack: gpui::WeakEntity<ChannelRack>,
    id: ChannelId,
    index: usize,
    locked: bool,
) -> PopupMenu {
    let lock = rack.clone();
    menu.item(
        PopupMenuItem::new(MUTE_MENU_SOLO).on_click(move |_, _, cx| {
            let _ = rack.update(cx, |rack, cx| rack.solo_index(index, cx));
        }),
    )
    .item(
        PopupMenuItem::new(MUTE_MENU_LOCK)
            .checked(locked)
            .on_click(move |_, _, cx| {
                let _ = lock.update(cx, |rack, cx| rack.lock_mute(id, cx));
            }),
    )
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
