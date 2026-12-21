//! The controller editor dialog: one layout per kind, then the LFO and the
//! target links.

use gpui::component::Sizable as _;
use gpui::component::WindowExt as _;
use gpui::component::button::Button;
use gpui::component::input::{Input, InputEvent, InputState};
use gpui::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, Hsla, IntoElement, ParentElement as _,
    Render, Styled as _, Subscription, Window, div, px,
};
use studio_core::{
    AutomationPoint, AutomationTarget, ChannelAutomation, ControllerField, ControllerId,
    ControllerKind, Lfo, MixerAutomation, MixerTrackIndex, Project, SlotAutomation, TargetLink,
    parse_formula,
};
use studio_state::{AppState, ProjectEvent};

use studio_ui::{CurveView, Knob, KnobSize, Lcd, LcdSize, theme};

use super::config::*;
use super::edits::{controller, set, set_kind, set_targets};

/// Opens the editor of controller `id`.
pub(crate) fn open(id: ControllerId, window: &mut Window, cx: &mut App) {
    let Some(current) = controller(id, cx) else {
        return;
    };
    let title = current.name.clone();
    let editor = cx.new(|cx| ControllerEditor::new(id, window, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .title(title.clone())
            .w(px(EDITOR_WIDTH))
            .child(editor.clone())
    });
}

/// Settings and links of one internal controller.
pub(crate) struct ControllerEditor {
    id: ControllerId,
    expression: Entity<InputState>,
    error: Option<String>,
    _subscriptions: [Subscription; 2],
}

impl ControllerEditor {
    fn new(id: ControllerId, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let text = match controller(id, cx).map(|controller| controller.kind) {
            Some(ControllerKind::Formula(formula)) => formula.expression,
            _ => String::new(),
        };
        let expression = cx.new(|cx| {
            let mut input = InputState::new(window, cx);
            input.set_value(text, window, cx);
            input
        });
        let project = AppState::global(cx).project.clone();
        let changes = cx.subscribe(&project, |_, _, event, cx| {
            if !matches!(event, ProjectEvent::Saved) {
                cx.notify();
            }
        });
        let typed = cx.subscribe_in(&expression, window, |this, input, event, _, cx| {
            if matches!(event, InputEvent::Blur | InputEvent::PressEnter { .. }) {
                let text = input.read(cx).value().to_string();
                this.apply_expression(text, cx);
            }
        });
        Self {
            id,
            expression,
            error: None,
            _subscriptions: [changes, typed],
        }
    }

    fn apply_expression(&mut self, text: String, cx: &mut Context<Self>) {
        match parse_formula(&text) {
            Ok(_) => {
                self.error = None;
                set_kind(
                    self.id,
                    |kind| {
                        if let ControllerKind::Formula(formula) = kind
                            && formula.expression != text
                        {
                            formula.expression = text;
                        }
                    },
                    cx,
                );
            }
            Err(error) => self.error = Some(error.to_string()),
        }
        cx.notify();
    }
}

/// A control with its name under it.
fn captioned(control: impl IntoElement, caption: &'static str, color: Hsla) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(CAPTION_GAP))
        .child(control)
        .child(div().text_xs().text_color(color).child(caption))
        .into_any_element()
}

fn row(children: Vec<AnyElement>) -> AnyElement {
    div()
        .flex()
        .flex_wrap()
        .items_end()
        .gap(px(GAP))
        .children(children)
        .into_any_element()
}

fn section(title: &'static str, color: Hsla, body: AnyElement) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(CAPTION_GAP))
        .child(div().text_xs().text_color(color).child(title))
        .child(body)
        .into_any_element()
}

/// A knob that commits a 0 to 1 value through `commit`.
fn knob(
    id: impl Into<gpui::ElementId>,
    label: &'static str,
    value: f32,
    text: impl Fn(f32) -> String + 'static,
    commit: impl Fn(f32, &mut App) + 'static,
) -> Knob {
    Knob::new(id, value.clamp(0.0, 1.0))
        .size(KnobSize::Small)
        .label(label.into())
        .value_text(move |value| text(value).into())
        .on_commit(move |value, _, cx| commit(value, cx))
}

fn percent(value: f32) -> String {
    format!("{:.0}%", value * 100.0)
}

fn bipolar_percent(value: f32) -> String {
    format!("{:+.0}%", (value * 2.0 - 1.0) * 100.0)
}

/// Knob position of an LFO speed on a log scale.
fn speed_knob(hz: f32) -> f32 {
    let (low, high) = LFO_KNOB_HZ;
    ((hz.clamp(low, high) / low).ln() / (high / low).ln()).clamp(0.0, 1.0)
}

fn speed_from_knob(value: f32) -> f32 {
    let (low, high) = LFO_KNOB_HZ;
    low * (high / low).powf(value.clamp(0.0, 1.0))
}

fn lcd(id: impl Into<gpui::ElementId>, text: String, hint: &'static str) -> Lcd {
    Lcd::new(id, text.into())
        .tip(hint)
        .min_chars(LCD_CHARS)
        .size(LcdSize::Compact)
}

fn step_index(current: usize, delta: i32, len: usize) -> usize {
    let last = len.saturating_sub(1) as i64;
    (current as i64 + i64::from(delta)).clamp(0, last) as usize
}

/// The channel after stepping `delta` places in the rack.
fn step_channel(
    project: &Project,
    channel: studio_core::ChannelId,
    delta: i32,
) -> Option<studio_core::ChannelId> {
    let count = project.channels.len();
    if count == 0 {
        return None;
    }
    let index = project.channel_index(channel).unwrap_or(0);
    project
        .channels
        .get(step_index(index, delta, count))
        .map(|channel| channel.id)
}

fn channel_name(project: &Project, channel: studio_core::ChannelId) -> String {
    project
        .channel(channel)
        .map_or_else(|| NO_CHANNEL.to_owned(), |channel| channel.name.clone())
}

fn track_name(project: &Project, track: MixerTrackIndex) -> String {
    if track.0 == 0 {
        return MASTER.to_owned();
    }
    project.mixer_track(track).map_or_else(
        || format!("{INSERT} {}", track.0),
        |strip| strip.name.clone(),
    )
}

/// A readable name for a link target.
fn target_name(project: &Project, target: AutomationTarget) -> String {
    match target {
        AutomationTarget::Channel { channel, param } => {
            let suffix = match param {
                ChannelAutomation::Volume => VOLUME_SUFFIX,
                ChannelAutomation::Pan => PAN_SUFFIX,
                ChannelAutomation::Pitch => PITCH_SUFFIX,
            };
            format!("{} {suffix}", channel_name(project, channel))
        }
        AutomationTarget::MixerTrack { track, param } => {
            let suffix = match param {
                MixerAutomation::Volume => VOLUME_SUFFIX,
                MixerAutomation::Pan => PAN_SUFFIX,
            };
            format!("{} {suffix}", track_name(project, track))
        }
        AutomationTarget::SendLevel { track, to } => format!(
            "{} {SEND_JOIN} {}",
            track_name(project, track),
            track_name(project, to)
        ),
        AutomationTarget::EffectSlot { slot, param } => {
            let suffix = match param {
                SlotAutomation::Mix => MIX_SUFFIX,
                SlotAutomation::Enabled => ENABLED_SUFFIX,
            };
            match project.effect_position(slot) {
                Some((track, index)) => format!(
                    "{} {SLOT_PREFIX} {} {suffix}",
                    track_name(project, track),
                    index + 1
                ),
                None => format!("{SLOT_PREFIX} {suffix}"),
            }
        }
        AutomationTarget::Processor { param, .. } => format!("{PARAM_TARGET} {}", param.0),
        AutomationTarget::Tempo => TEMPO_TARGET.to_owned(),
    }
}

/// Targets offered by the link menu: tempo, used mixer tracks and channels.
fn link_choices(project: &Project) -> Vec<(String, AutomationTarget)> {
    let mut choices = vec![(TEMPO_TARGET.to_owned(), AutomationTarget::Tempo)];
    for (index, _) in project.mixer.tracks.iter().enumerate() {
        let Ok(index) = u16::try_from(index) else {
            continue;
        };
        let track = MixerTrackIndex(index);
        let used = index == 0 || project.channels.iter().any(|c| c.mixer_track == track);
        if !used {
            continue;
        }
        for param in [MixerAutomation::Volume, MixerAutomation::Pan] {
            let target = AutomationTarget::MixerTrack { track, param };
            choices.push((target_name(project, target), target));
        }
        let Some(strip) = project.mixer_track(track) else {
            continue;
        };
        for send in &strip.sends {
            let target = AutomationTarget::SendLevel { track, to: send.to };
            choices.push((target_name(project, target), target));
        }
        for effect in &strip.effects {
            for param in [SlotAutomation::Mix, SlotAutomation::Enabled] {
                let target = AutomationTarget::EffectSlot {
                    slot: effect.id,
                    param,
                };
                choices.push((target_name(project, target), target));
            }
        }
    }
    for channel in &project.channels {
        for param in [ChannelAutomation::Volume, ChannelAutomation::Pan] {
            let target = AutomationTarget::Channel {
                channel: channel.id,
                param,
            };
            choices.push((target_name(project, target), target));
        }
    }
    choices
}

fn lfo_section(id: ControllerId, lfo: Lfo, muted: Hsla) -> AnyElement {
    let shape_index = LFO_SHAPES
        .iter()
        .position(|(shape, _)| *shape == lfo.shape)
        .unwrap_or(0);
    let shape = Button::new("lfo-shape")
        .xsmall()
        .label(LFO_SHAPES[shape_index].1)
        .on_click(move |_, _, cx| {
            let (next, _) = LFO_SHAPES[(shape_index + 1) % LFO_SHAPES.len()];
            set(id, ControllerField::Lfo(Lfo { shape: next, ..lfo }), cx);
        });
    let sync_index = LFO_SYNC_STEPS
        .iter()
        .position(|step| *step == lfo.sync_beats)
        .unwrap_or(0);
    let sync_text = lfo
        .sync_beats
        .map_or_else(|| LFO_FREE.to_owned(), |beats| format!("{beats}"));
    let change_sync = move |delta: i32, cx: &mut App| {
        let index = step_index(sync_index, delta, LFO_SYNC_STEPS.len());
        let sync_beats = LFO_SYNC_STEPS[index];
        if sync_beats != lfo.sync_beats {
            set(id, ControllerField::Lfo(Lfo { sync_beats, ..lfo }), cx);
        }
    };
    let sync = lcd("lfo-sync", sync_text, LFO_SYNC_HINT)
        .on_drag(move |delta, _, cx| change_sync(delta, cx))
        .on_step(move |delta, _, cx| change_sync(delta, cx));
    let amount = knob(
        "lfo-amount",
        LFO_AMOUNT,
        (lfo.amount + 1.0) / 2.0,
        bipolar_percent,
        move |value, cx| {
            let amount = value * 2.0 - 1.0;
            set(id, ControllerField::Lfo(Lfo { amount, ..lfo }), cx);
        },
    )
    .bipolar(true)
    .default_value(0.5);
    let speed = knob(
        "lfo-speed",
        LFO_SPEED,
        speed_knob(lfo.speed_hz),
        |value| format!("{:.2} Hz", speed_from_knob(value)),
        move |value, cx| {
            let speed_hz = speed_from_knob(value);
            set(id, ControllerField::Lfo(Lfo { speed_hz, ..lfo }), cx);
        },
    );
    section(
        LFO,
        muted,
        row(vec![
            captioned(shape, SHAPES, muted),
            captioned(amount, LFO_AMOUNT, muted),
            captioned(speed, LFO_SPEED, muted),
            captioned(sync, LFO_SYNC, muted),
        ]),
    )
}

fn peak_section(
    id: ControllerId,
    project: &Project,
    kind: &ControllerKind,
    muted: Hsla,
) -> AnyElement {
    let ControllerKind::Peak(peak) = kind else {
        return div().into_any_element();
    };
    let peak = peak.clone();
    let source = peak.source;
    let max_track = project.mixer.tracks.len().saturating_sub(1);
    let change_source = move |delta: i32, cx: &mut App| {
        let index = step_index(usize::from(source.0), delta, max_track + 1);
        let next = MixerTrackIndex(u16::try_from(index).unwrap_or(source.0));
        if next != source {
            set(id, ControllerField::Source(next), cx);
        }
    };
    let ms = |value: f32| format!("{:.0} ms", value * PEAK_KNOB_MS);
    row(vec![
        captioned(
            lcd("peak-source", source.0.to_string(), SOURCE_HINT)
                .on_drag(move |delta, _, cx| change_source(delta, cx))
                .on_step(move |delta, _, cx| change_source(delta, cx)),
            SOURCE,
            muted,
        ),
        captioned(
            knob("peak-base", BASE, peak.base, percent, move |value, cx| {
                set(id, ControllerField::Base(value), cx);
            }),
            BASE,
            muted,
        ),
        captioned(
            knob(
                "peak-volume",
                VOLUME,
                (peak.volume + 1.0) / 2.0,
                bipolar_percent,
                move |value, cx| set(id, ControllerField::Volume(value * 2.0 - 1.0), cx),
            )
            .bipolar(true)
            .default_value(1.0),
            VOLUME,
            muted,
        ),
        captioned(
            knob(
                "peak-tension",
                TENSION,
                (peak.tension + 1.0) / 2.0,
                bipolar_percent,
                move |value, cx| set(id, ControllerField::Tension(value * 2.0 - 1.0), cx),
            )
            .bipolar(true)
            .default_value(0.5),
            TENSION,
            muted,
        ),
        captioned(
            knob(
                "peak-attack",
                ATTACK,
                peak.attack_ms / PEAK_KNOB_MS,
                ms,
                move |value, cx| set(id, ControllerField::AttackMs(value * PEAK_KNOB_MS), cx),
            ),
            ATTACK,
            muted,
        ),
        captioned(
            knob(
                "peak-release",
                RELEASE,
                peak.release_ms / PEAK_KNOB_MS,
                ms,
                move |value, cx| set(id, ControllerField::ReleaseMs(value * PEAK_KNOB_MS), cx),
            ),
            RELEASE,
            muted,
        ),
    ])
}

fn envelope_curve(points: &[AutomationPoint]) -> Vec<[f32; 2]> {
    let end = points.last().map_or(1, |point| point.time.0.max(1)) as f32;
    points
        .iter()
        .map(|point| [point.time.0 as f32 / end, point.value])
        .collect()
}

fn envelope_section(
    id: ControllerId,
    project: &Project,
    kind: &ControllerKind,
    muted: Hsla,
) -> AnyElement {
    let ControllerKind::Envelope(envelope) = kind else {
        return div().into_any_element();
    };
    let channel = envelope.channel;
    let channel_lcd = channel_lcd(id, project, channel);
    let count = envelope.points.len();
    let sustain = envelope.sustain;
    let change_sustain = move |delta: i32, cx: &mut App| {
        // Index 0 is off; point n is n + 1.
        let current = sustain.map_or(0, |index| usize::from(index) + 1);
        let next = step_index(current, delta, count + 1);
        let value = next
            .checked_sub(1)
            .and_then(|index| u16::try_from(index).ok());
        if value != sustain {
            set_kind(
                id,
                |kind| {
                    if let ControllerKind::Envelope(envelope) = kind {
                        envelope.sustain = value;
                    }
                },
                cx,
            );
        }
    };
    let sustain_text =
        sustain.map_or_else(|| SUSTAIN_OFF.to_owned(), |index| (index + 1).to_string());
    let presets = envelope_presets()
        .into_iter()
        .enumerate()
        .map(|(index, (label, points, sustain))| {
            Button::new(("envelope-preset", index))
                .xsmall()
                .label(label)
                .on_click(move |_, _, cx| {
                    let (points, sustain) = (points.clone(), sustain);
                    set_kind(
                        id,
                        |kind| {
                            if let ControllerKind::Envelope(envelope) = kind {
                                envelope.points = points;
                                envelope.sustain = sustain;
                            }
                        },
                        cx,
                    );
                })
                .into_any_element()
        })
        .collect::<Vec<_>>();
    div()
        .flex()
        .flex_col()
        .gap(px(GAP))
        .child(
            CurveView::new(envelope_curve(&envelope.points))
                .width(px(ENVELOPE_WIDTH))
                .height(px(PAD_SIZE)),
        )
        .child(section(SHAPES, muted, row(presets)))
        .child(row(vec![
            captioned(channel_lcd, CHANNEL, muted),
            captioned(
                lcd("envelope-sustain", sustain_text, SUSTAIN_HINT)
                    .on_drag(move |delta, _, cx| change_sustain(delta, cx))
                    .on_step(move |delta, _, cx| change_sustain(delta, cx)),
                SUSTAIN,
                muted,
            ),
        ]))
        .into_any_element()
}

/// An LCD that steps the controller's channel through the rack.
fn channel_lcd(id: ControllerId, project: &Project, channel: studio_core::ChannelId) -> Lcd {
    let change = move |delta: i32, cx: &mut App| {
        let project = AppState::global(cx).project.read(cx).project();
        let Some(next) = step_channel(project, channel, delta) else {
            return;
        };
        if next != channel {
            set_kind(
                id,
                |kind| match kind {
                    ControllerKind::Envelope(envelope) => envelope.channel = next,
                    ControllerKind::Keyboard(keyboard) => keyboard.channel = next,
                    _ => {}
                },
                cx,
            );
        }
    };
    lcd(
        "controller-channel",
        channel_name(project, channel),
        CHANNEL_HINT,
    )
    .on_drag(move |delta, _, cx| change(delta, cx))
    .on_step(move |delta, _, cx| change(delta, cx))
}

fn keyboard_section(
    id: ControllerId,
    project: &Project,
    kind: &ControllerKind,
    muted: Hsla,
) -> AnyElement {
    let ControllerKind::Keyboard(keyboard) = kind else {
        return div().into_any_element();
    };
    let (low, high) = (keyboard.key_low, keyboard.key_high);
    let change = move |high_end: bool, delta: i32, cx: &mut App| {
        let (mut next_low, mut next_high) = (low, high);
        let step = |key: u8| {
            u8::try_from((i32::from(key) + delta).clamp(0, i32::from(studio_core::MIDI_KEY_MAX)))
                .unwrap_or(key)
        };
        if high_end {
            next_high = step(high).max(low.saturating_add(1));
        } else {
            next_low = step(low).min(high.saturating_sub(1));
        }
        if (next_low, next_high) != (low, high) {
            set_kind(
                id,
                |kind| {
                    if let ControllerKind::Keyboard(keyboard) = kind {
                        keyboard.key_low = next_low;
                        keyboard.key_high = next_high;
                    }
                },
                cx,
            );
        }
    };
    row(vec![
        captioned(channel_lcd(id, project, keyboard.channel), CHANNEL, muted),
        captioned(
            lcd("key-low", low.to_string(), KEY_HINT)
                .on_drag(move |delta, _, cx| change(false, delta, cx))
                .on_step(move |delta, _, cx| change(false, delta, cx)),
            KEY_LOW,
            muted,
        ),
        captioned(
            lcd("key-high", high.to_string(), KEY_HINT)
                .on_drag(move |delta, _, cx| change(true, delta, cx))
                .on_step(move |delta, _, cx| change(true, delta, cx)),
            KEY_HIGH,
            muted,
        ),
    ])
}

/// Commits one formula knob.
fn formula_knob(id: ControllerId, which: usize, label: &'static str, value: f32) -> AnyElement {
    knob(
        ("formula-knob", which),
        label,
        value,
        percent,
        move |value, cx| {
            set_kind(
                id,
                |kind| {
                    if let ControllerKind::Formula(formula) = kind {
                        match which {
                            0 => formula.a = value,
                            1 => formula.b = value,
                            _ => formula.c = value,
                        }
                    }
                },
                cx,
            );
        },
    )
    .into_any_element()
}

/// Commits one X-Y axis.
fn axis_knob(id: ControllerId, vertical: bool, label: &'static str, value: f32) -> AnyElement {
    knob(
        ("xy-knob", usize::from(vertical)),
        label,
        value,
        percent,
        move |value, cx| {
            set_kind(
                id,
                |kind| {
                    if let ControllerKind::Xy(xy) = kind {
                        if vertical {
                            xy.y = value;
                        } else {
                            xy.x = value;
                        }
                    }
                },
                cx,
            );
        },
    )
    .into_any_element()
}

fn links_section(
    id: ControllerId,
    project: &Project,
    targets: &[TargetLink],
    outputs: u8,
    muted: Hsla,
) -> AnyElement {
    let choices = link_choices(project);
    let add = Button::new("link-target")
        .xsmall()
        .label(ADD_TARGET)
        .dropdown_caret(true)
        .dropdown_menu(move |menu, _, _| {
            choices.iter().fold(menu, |menu, (label, target)| {
                let target = *target;
                menu.item(PopupMenuItem::new(label.clone()).on_click(move |_, _, cx| {
                    set_targets(
                        id,
                        |targets| {
                            if !targets.iter().any(|link| link.target == target) {
                                targets.push(TargetLink::full(target));
                            }
                        },
                        cx,
                    );
                }))
            })
        });
    let rows = targets
        .iter()
        .enumerate()
        .map(|(index, link)| {
            let link = *link;
            let update = move |change: fn(&mut TargetLink, f32), value: f32, cx: &mut App| {
                set_targets(
                    id,
                    |targets| {
                        if let Some(existing) =
                            targets.iter_mut().find(|other| other.target == link.target)
                        {
                            change(existing, value);
                        }
                    },
                    cx,
                );
            };
            let output = Button::new(("link-output", index))
                .xsmall()
                .label(format!("{OUTPUT_PREFIX} {}", link.output + 1))
                .on_click(move |_, _, cx| {
                    let next = (link.output + 1) % outputs.max(1);
                    update(|link, value| link.output = value as u8, f32::from(next), cx);
                });
            let unlink = Button::new(("link-unlink", index))
                .xsmall()
                .label(UNLINK)
                .on_click(move |_, _, cx| {
                    set_targets(
                        id,
                        |targets| targets.retain(|other| other.target != link.target),
                        cx,
                    );
                });
            div()
                .flex()
                .items_center()
                .gap(px(GAP))
                .child(
                    div()
                        .flex_1()
                        .truncate()
                        .child(target_name(project, link.target)),
                )
                .child(output)
                .child(knob(
                    ("link-min", index),
                    LINK_MIN,
                    link.min,
                    percent,
                    move |value, cx| {
                        update(|link, value| link.min = value, value, cx);
                    },
                ))
                .child(knob(
                    ("link-max", index),
                    LINK_MAX,
                    link.max,
                    percent,
                    move |value, cx| {
                        update(|link, value| link.max = value, value, cx);
                    },
                ))
                .child(unlink)
                .into_any_element()
        })
        .collect::<Vec<_>>();
    let body = if rows.is_empty() {
        vec![
            div()
                .text_xs()
                .text_color(muted)
                .child(NO_TARGETS)
                .into_any_element(),
        ]
    } else {
        rows
    };
    section(
        TARGETS,
        muted,
        div()
            .flex()
            .flex_col()
            .gap(px(CAPTION_GAP))
            .children(body)
            .child(add)
            .into_any_element(),
    )
}

impl Render for ControllerEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme(cx).colors;
        let muted = colors.text_muted;
        let id = self.id;
        let project = AppState::global(cx).project.read(cx).project();
        let Some(current) = project.controller(id).cloned() else {
            return div();
        };
        let tag = current.kind.tag();
        let kind_label = match &current.kind {
            ControllerKind::Peak(_) => KIND_PEAK,
            ControllerKind::Envelope(_) => KIND_ENVELOPE,
            ControllerKind::Keyboard(_) => KIND_KEYBOARD,
            ControllerKind::Formula(_) => KIND_FORMULA,
            ControllerKind::Xy(_) => KIND_XY,
        };
        let body = match &current.kind {
            ControllerKind::Peak(_) => peak_section(id, project, &current.kind, muted),
            ControllerKind::Envelope(_) => envelope_section(id, project, &current.kind, muted),
            ControllerKind::Keyboard(_) => keyboard_section(id, project, &current.kind, muted),
            ControllerKind::Formula(formula) => {
                let presets = FORMULA_PRESETS
                    .iter()
                    .enumerate()
                    .map(|(index, (label, text))| {
                        let entity = cx.entity().downgrade();
                        let input = self.expression.clone();
                        Button::new(("formula-preset", index))
                            .xsmall()
                            .label(*label)
                            .on_click(move |_, window, cx| {
                                input.update(cx, |input, cx| input.set_value(*text, window, cx));
                                let _ = entity.update(cx, |editor, cx| {
                                    editor.apply_expression((*text).to_owned(), cx);
                                });
                            })
                            .into_any_element()
                    })
                    .collect();
                div()
                    .flex()
                    .flex_col()
                    .gap(px(GAP))
                    .child(Input::new(&self.expression))
                    .child(div().text_xs().text_color(muted).child(EXPRESSION_HINT))
                    .children(
                        self.error
                            .clone()
                            .map(|error| div().text_xs().text_color(colors.accent).child(error)),
                    )
                    .child(row(presets))
                    .child(row(vec![
                        captioned(formula_knob(id, 0, KNOB_A, formula.a), KNOB_A, muted),
                        captioned(formula_knob(id, 1, KNOB_B, formula.b), KNOB_B, muted),
                        captioned(formula_knob(id, 2, KNOB_C, formula.c), KNOB_C, muted),
                    ]))
                    .into_any_element()
            }
            ControllerKind::Xy(xy) => {
                let pad = div()
                    .relative()
                    .size(px(PAD_SIZE))
                    .border_1()
                    .border_color(colors.border)
                    .bg(colors.background)
                    .child(
                        div()
                            .absolute()
                            .left(px(xy.x * (PAD_SIZE - DOT_SIZE)))
                            .top(px((1.0 - xy.y) * (PAD_SIZE - DOT_SIZE)))
                            .size(px(DOT_SIZE))
                            .rounded_full()
                            .bg(colors.accent),
                    );
                row(vec![
                    pad.into_any_element(),
                    captioned(axis_knob(id, false, AXIS_X, xy.x), AXIS_X, muted),
                    captioned(axis_knob(id, true, AXIS_Y, xy.y), AXIS_Y, muted),
                ])
            }
        };
        let lfo = current.kind.lfo().map(|lfo| lfo_section(id, *lfo, muted));
        div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .text_sm()
            .text_color(colors.text)
            .child(div().text_xs().text_color(muted).child(kind_label))
            .child(body)
            .children(lfo)
            .child(links_section(
                id,
                project,
                &current.targets,
                tag.outputs(),
                muted,
            ))
    }
}
