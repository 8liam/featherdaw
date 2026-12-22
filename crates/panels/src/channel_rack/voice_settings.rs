//! The Misc, Arp and MIDI out sections of the channel settings dialog, and
//! a layer channel's children, as on FL's channel settings tabs.

use gpui::component::Sizable as _;
use gpui::{
    App, Hsla, IntoElement, ParentElement as _, SharedString, Styled as _, div,
    prelude::FluentBuilder as _, px,
};
use studio_core::config::{
    ARP_GATE_MAX, ARP_GATE_MIN, ARP_RANGE_MAX, ARP_REPEAT_MAX, CUT_GROUP_MAX, SLIDE_MS_MAX,
};
use studio_core::rack::{bar_beat_step, steps_per_bar, steps_per_signature_beat};
use studio_core::{
    ChannelField, ChannelId, ChannelKind, ChannelVoice, Edit, MAX_LOOP_STEPS, MAX_MIXER_TRACKS,
    MixerTrackIndex, Project, TimeSignature,
};
use studio_state::AppState;
use studio_ui::TooltipExt as _;
use studio_ui::{Lcd, LcdSize};

use super::channel_menu::loop_label;
use super::config::*;
use super::settings::captioned;
use super::types::{apply, batch};

/// A value change of one voice control.
type Change = fn(ChannelVoice, i32) -> ChannelVoice;

/// The Misc section: cut groups, cut itself, mono, portamento and slide.
pub(super) fn misc_section(id: ChannelId, voice: ChannelVoice, muted: Hsla) -> impl IntoElement {
    let group = |group: u8| {
        if group == 0 {
            SETTINGS_NO_GROUP.to_owned()
        } else {
            group.to_string()
        }
    };
    section(
        SETTINGS_MISC,
        muted,
        [
            control(
                id,
                "cut",
                group(voice.cut),
                SETTINGS_CUT,
                SETTINGS_CUT_HINT,
                muted,
                |v, d| ChannelVoice {
                    cut: step_u8(v.cut, d, 0, CUT_GROUP_MAX),
                    ..v
                },
            ),
            control(
                id,
                "cut-by",
                group(voice.cut_by),
                SETTINGS_CUT_BY,
                SETTINGS_CUT_BY_HINT,
                muted,
                |v, d| ChannelVoice {
                    cut_by: step_u8(v.cut_by, d, 0, CUT_GROUP_MAX),
                    ..v
                },
            ),
            cut_itself_control(id, voice.cuts_itself(), muted),
            control(
                id,
                "mono",
                on_off(voice.mono),
                SETTINGS_MONO,
                SETTINGS_MONO_HINT,
                muted,
                |v, _| ChannelVoice { mono: !v.mono, ..v },
            ),
            control(
                id,
                "porta",
                on_off(voice.porta),
                SETTINGS_PORTA,
                SETTINGS_PORTA_HINT,
                muted,
                |v, _| ChannelVoice {
                    porta: !v.porta,
                    ..v
                },
            ),
            control(
                id,
                "slide",
                format!("{:.0}", voice.slide_ms),
                SETTINGS_SLIDE,
                SETTINGS_SLIDE_HINT,
                muted,
                |v, d| ChannelVoice {
                    slide_ms: (v.slide_ms + d as f32 * SLIDE_STEP_MS).clamp(0.0, SLIDE_MS_MAX),
                    ..v
                },
            ),
        ],
    )
}

/// The Time section: swing mix and time shift.
pub(super) fn time_section(id: ChannelId, voice: ChannelVoice, muted: Hsla) -> impl IntoElement {
    section(
        SETTINGS_TIME,
        muted,
        [
            control(
                id,
                "swing-mix",
                format!("{:.0}", voice.swing_mix * PERCENT),
                SETTINGS_SWING_MIX,
                SETTINGS_SWING_MIX_HINT,
                muted,
                |v, d| ChannelVoice {
                    swing_mix: (v.swing_mix + d as f32 * SWING_MIX_STEP).clamp(0.0, 1.0),
                    ..v
                },
            ),
            control(
                id,
                "time-shift",
                format!("{:.0}", voice.time_shift * PERCENT),
                SETTINGS_TIME_SHIFT,
                SETTINGS_TIME_SHIFT_HINT,
                muted,
                |v, d| ChannelVoice {
                    time_shift: (v.time_shift + d as f32 * TIME_SHIFT_STEP).clamp(0.0, 1.0),
                    ..v
                },
            ),
        ],
    )
}

/// The Loop section: the channel's loop length as Bar:Beat:Step, each
/// field moving the whole length by its unit. Down to 0 follows the pattern.
pub(super) fn loop_section(
    id: ChannelId,
    steps: Option<u32>,
    signature: TimeSignature,
    muted: Hsla,
) -> impl IntoElement {
    let text = steps.map(|steps| bar_beat_step(steps, signature));
    let mut fields = text.iter().flat_map(|text| text.split(':'));
    let mut field = |key: &'static str, caption: &'static str, unit: u32| {
        let text = fields.next().unwrap_or(SETTINGS_NO_GROUP).to_owned();
        let lcd = Lcd::new((key, id.0 as usize), text.into())
            .tip(SETTINGS_LOOP_HINT)
            .min_chars(VOICE_CHARS)
            .size(LcdSize::Compact)
            .on_drag(move |delta, _, cx| change_loop(id, delta, unit, cx))
            .on_step(move |delta, _, cx| change_loop(id, delta, unit, cx));
        captioned(lcd, caption, muted).into_any_element()
    };
    let controls = [
        field("loop-bar", SETTINGS_LOOP_BAR, steps_per_bar(signature)),
        field(
            "loop-beat",
            SETTINGS_LOOP_BEAT,
            steps_per_signature_beat(signature),
        ),
        field("loop-step", SETTINGS_LOOP_STEP, 1),
    ];
    let title = match steps {
        Some(steps) => format!("{SETTINGS_LOOP}: {}", loop_label(steps, signature)),
        None => format!("{SETTINGS_LOOP}: {}", MENU_LOOP_PATTERN.to_lowercase()),
    };
    section(title, muted, controls)
}

/// Moves the loop length of `id` by `delta` units of `unit` steps.
pub(super) fn change_loop(id: ChannelId, delta: i32, unit: u32, cx: &mut App) {
    let project = AppState::global(cx).project.read(cx).project();
    let Some(current) = project.channel(id).map(|channel| channel.loop_steps) else {
        return;
    };
    let moved = i64::from(current.unwrap_or(0)) + i64::from(delta) * i64::from(unit);
    let steps = u32::try_from(moved.clamp(0, i64::from(MAX_LOOP_STEPS))).unwrap_or(0);
    let next = (steps > 0).then_some(steps);
    if next != current {
        apply(
            batch(
                SET_LOOP,
                vec![Edit::SetChannel {
                    id,
                    field: ChannelField::LoopSteps(next),
                }],
            ),
            cx,
        );
    }
}

/// The MIDI out section of an instrument channel: the mixer track whose
/// note-reading effects also get its notes. Stepping below track 0 turns
/// it off.
pub(super) fn midi_out_section(
    id: ChannelId,
    voice: ChannelVoice,
    muted: Hsla,
) -> impl IntoElement {
    let text = voice
        .note_target
        .map_or_else(|| SETTINGS_OFF.to_owned(), |track| track.0.to_string());
    section(
        SETTINGS_MIDI_OUT,
        muted,
        [control(
            id,
            "note-target",
            text,
            SETTINGS_NOTE_TARGET,
            SETTINGS_NOTE_TARGET_HINT,
            muted,
            |v, d| {
                let last = i32::try_from(MAX_MIXER_TRACKS - 1).unwrap_or(i32::MAX);
                let current = v.note_target.map_or(-1, |track| i32::from(track.0));
                let next = current.saturating_add(d).clamp(-1, last);
                ChannelVoice {
                    note_target: u16::try_from(next).ok().map(MixerTrackIndex),
                    ..v
                }
            },
        )],
    )
}

/// The Arp section.
pub(super) fn arp_section(id: ChannelId, voice: ChannelVoice, muted: Hsla) -> impl IntoElement {
    let arp = voice.arp;
    let direction = label_of(&ARP_DIRECTIONS, arp.direction);
    let chord = label_of(&ARP_CHORDS, arp.chord);
    let time = ARP_TIMES
        .iter()
        .find(|(ticks, _)| *ticks == arp.time_ticks)
        .map_or_else(
            || arp.time_ticks.to_string(),
            |(_, label)| (*label).to_owned(),
        );
    let row = section(
        SETTINGS_ARP,
        muted,
        [
            control(
                id,
                "arp-direction",
                direction.to_owned(),
                SETTINGS_ARP_DIRECTION,
                SETTINGS_ARP_DIRECTION_HINT,
                muted,
                |mut v, d| {
                    v.arp.direction = cycle(&ARP_DIRECTIONS, v.arp.direction, d);
                    v
                },
            ),
            control(
                id,
                "arp-range",
                arp.range.to_string(),
                SETTINGS_ARP_RANGE,
                SETTINGS_ARP_RANGE_HINT,
                muted,
                |mut v, d| {
                    v.arp.range = step_u8(v.arp.range, d, 1, ARP_RANGE_MAX);
                    v
                },
            ),
            control(
                id,
                "arp-time",
                time,
                SETTINGS_ARP_TIME,
                SETTINGS_ARP_TIME_HINT,
                muted,
                |mut v, d| {
                    let at = ARP_TIMES
                        .iter()
                        .position(|(ticks, _)| *ticks >= v.arp.time_ticks)
                        .unwrap_or(ARP_TIMES.len() - 1);
                    let next = (at as i32 + d.signum()).clamp(0, ARP_TIMES.len() as i32 - 1);
                    v.arp.time_ticks = ARP_TIMES[next as usize].0;
                    v
                },
            ),
        ],
    );
    let second = section(
        "",
        muted,
        [
            control(
                id,
                "arp-gate",
                format!("{:.0}", arp.gate * PERCENT),
                SETTINGS_ARP_GATE,
                SETTINGS_ARP_GATE_HINT,
                muted,
                |mut v, d| {
                    v.arp.gate =
                        (v.arp.gate + d as f32 * GATE_STEP).clamp(ARP_GATE_MIN, ARP_GATE_MAX);
                    v
                },
            ),
            control(
                id,
                "arp-repeat",
                arp.repeat.to_string(),
                SETTINGS_ARP_REPEAT,
                SETTINGS_ARP_REPEAT_HINT,
                muted,
                |mut v, d| {
                    v.arp.repeat = step_u8(v.arp.repeat, d, 1, ARP_REPEAT_MAX);
                    v
                },
            ),
            control(
                id,
                "arp-chord",
                chord.to_owned(),
                SETTINGS_ARP_CHORD,
                SETTINGS_ARP_CHORD_HINT,
                muted,
                |mut v, d| {
                    v.arp.chord = cycle(&ARP_CHORDS, v.arp.chord, d);
                    v
                },
            ),
        ],
    );
    div()
        .flex()
        .flex_col()
        .gap(px(GAP))
        .child(row)
        .child(second)
}

/// A layer channel's children, with the button that replaces them with the
/// selected channels.
pub(super) fn children_section(
    id: ChannelId,
    project: &Project,
    children: &[ChannelId],
    muted: Hsla,
) -> impl IntoElement {
    let names = children
        .iter()
        .filter_map(|child| project.channel(*child))
        .map(|child| child.name.as_str())
        .collect::<Vec<_>>();
    let text = if names.is_empty() {
        SETTINGS_NO_CHILDREN.to_owned()
    } else {
        names.join(", ")
    };
    div()
        .flex()
        .items_center()
        .gap(px(GAP))
        .child(div().text_color(muted).child(SETTINGS_CHILDREN))
        .child(div().flex_1().truncate().child(text))
        .child(
            studio_ui::button("set-layer-children")
                .xsmall()
                .label(SETTINGS_SET_CHILDREN)
                .tip(SETTINGS_SET_CHILDREN_HINT)
                .on_click(move |_, _, cx| set_children_from_selection(id, cx)),
        )
}

/// Makes the selected channels, minus layers and the layer itself, the
/// children of layer `id`, in rack order.
pub(super) fn set_children_from_selection(id: ChannelId, cx: &mut App) {
    let app = AppState::global(cx);
    let selected = app.workspace.read(cx).selected_channels.clone();
    let project = app.project.read(cx).project();
    let children = layer_children_of(project, id, |child| selected.contains(&child));
    if project.channel(id).map(|channel| channel.layer_children()) == Some(&children[..]) {
        return;
    }
    apply(
        batch(
            SET_CHILDREN,
            vec![Edit::SetChannel {
                id,
                field: ChannelField::Kind(ChannelKind::Layer { children }),
            }],
        ),
        cx,
    );
}

/// The channels `chosen` picks that can be children of layer `id`, in
/// rack order.
pub(super) fn layer_children_of(
    project: &Project,
    id: ChannelId,
    chosen: impl Fn(ChannelId) -> bool,
) -> Vec<ChannelId> {
    project
        .channels
        .iter()
        .filter(|channel| channel.id != id && chosen(channel.id))
        .filter(|channel| !matches!(channel.kind, ChannelKind::Layer { .. }))
        .map(|channel| channel.id)
        .collect()
}

fn section<const N: usize>(
    title: impl Into<SharedString>,
    muted: Hsla,
    controls: [gpui::AnyElement; N],
) -> impl IntoElement {
    let title = title.into();
    div()
        .flex()
        .flex_col()
        .gap(px(SETTINGS_CAPTION_GAP))
        .when_some((!title.is_empty()).then_some(title), |this, title| {
            this.child(div().text_xs().text_color(muted).child(title))
        })
        .child(
            div()
                .flex()
                .items_end()
                .gap(px(SETTINGS_CONTROL_GAP))
                .children(controls),
        )
}

fn control(
    id: ChannelId,
    key: &'static str,
    text: String,
    caption: &'static str,
    hint: &'static str,
    muted: Hsla,
    change: Change,
) -> gpui::AnyElement {
    let lcd = Lcd::new((key, id.0 as usize), text.into())
        .tip(hint)
        .min_chars(VOICE_CHARS)
        .size(LcdSize::Compact)
        .on_drag(move |delta, _, cx| change_voice(id, delta, change, cx))
        .on_step(move |delta, _, cx| change_voice(id, delta, change, cx));
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(SETTINGS_CAPTION_GAP))
        .child(lcd)
        .child(div().text_xs().text_color(muted).child(caption))
        .into_any_element()
}

/// The Cut itself switch. It needs the whole project to find a free group,
/// so it cannot be a plain `Change`.
fn cut_itself_control(id: ChannelId, on: bool, muted: Hsla) -> gpui::AnyElement {
    let lcd = Lcd::new(("cut-itself", id.0 as usize), on_off(on).into())
        .tip(SETTINGS_CUT_ITSELF_HINT)
        .min_chars(VOICE_CHARS)
        .size(LcdSize::Compact)
        .on_step(move |delta, _, cx| {
            if delta != 0 {
                toggle_cut_itself(id, cx);
            }
        });
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(SETTINGS_CAPTION_GAP))
        .child(lcd)
        .child(div().text_xs().text_color(muted).child(SETTINGS_CUT_ITSELF))
        .into_any_element()
}

/// Turns FL's Cut itself on or off for channel `id`. Layers play no notes,
/// and with every group taken there is nothing to turn on.
pub(super) fn toggle_cut_itself(id: ChannelId, cx: &mut App) {
    let project = AppState::global(cx).project.read(cx).project();
    let Some(channel) = project.channel(id) else {
        return;
    };
    if matches!(channel.kind, ChannelKind::Layer { .. }) {
        return;
    }
    let on = !channel.voice.cuts_itself();
    let Some(next) = project.cut_itself_voice(id, on) else {
        return;
    };
    apply(
        batch(
            SET_CUT_ITSELF,
            vec![Edit::SetChannel {
                id,
                field: ChannelField::Voice(next),
            }],
        ),
        cx,
    );
}

fn change_voice(id: ChannelId, delta: i32, change: Change, cx: &mut App) {
    if delta == 0 {
        return;
    }
    let project = AppState::global(cx).project.read(cx).project();
    let Some(voice) = project.channel(id).map(|channel| channel.voice) else {
        return;
    };
    let next = change(voice, delta).clamped();
    if next != voice {
        apply(
            batch(
                SET_VOICE,
                vec![Edit::SetChannel {
                    id,
                    field: ChannelField::Voice(next),
                }],
            ),
            cx,
        );
    }
}

fn on_off(on: bool) -> String {
    if on { SETTINGS_ON } else { SETTINGS_OFF }.to_owned()
}

fn step_u8(value: u8, delta: i32, min: u8, max: u8) -> u8 {
    let next = (i32::from(value) + delta).clamp(i32::from(min), i32::from(max));
    u8::try_from(next).unwrap_or(value)
}

fn label_of<T: PartialEq + Copy>(options: &[(T, &'static str)], value: T) -> &'static str {
    options
        .iter()
        .find(|(option, _)| *option == value)
        .map_or("", |(_, label)| label)
}

/// The option `delta` places after `value`, wrapping around.
fn cycle<T: PartialEq + Copy>(options: &[(T, &'static str)], value: T, delta: i32) -> T {
    let len = options.len() as i32;
    let at = options
        .iter()
        .position(|(option, _)| *option == value)
        .unwrap_or(0) as i32;
    options[(at + delta.signum()).rem_euclid(len) as usize].0
}

#[cfg(test)]
mod tests {
    use studio_core::{ArpDirection, Channel};

    use super::*;

    #[test]
    fn directions_cycle_both_ways() {
        assert_eq!(
            cycle(&ARP_DIRECTIONS, ArpDirection::Off, 1),
            ArpDirection::Up
        );
        assert_eq!(
            cycle(&ARP_DIRECTIONS, ArpDirection::Off, -1),
            ArpDirection::Random
        );
    }

    #[test]
    fn layer_children_skip_layers_and_the_layer_itself() {
        let mut project = Project::new_default();
        let layer = ChannelId(900);
        let other = ChannelId(901);
        project
            .channels
            .push(Channel::layer(layer, "L", Vec::new()));
        project
            .channels
            .push(Channel::layer(other, "M", Vec::new()));
        let all = layer_children_of(&project, layer, |_| true);
        let expected: Vec<_> = project.channels[..4].iter().map(|c| c.id).collect();
        assert_eq!(all, expected);
    }
}
