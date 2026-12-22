//! Channel settings: a left-click on the channel button opens the plugin
//! editor of an instrument, or this dialog for a sampler, audio or layer
//! channel. The channel menu opens the dialog for any channel, for its Misc
//! and Arp sections.

use gpui::component::WindowExt as _;
use gpui::{
    App, AppContext as _, Context, Hsla, IntoElement, ParentElement as _, Render, Styled as _,
    Subscription, Window, div, prelude::FluentBuilder as _, px,
};
use studio_core::config::CHANNEL_VOLUME_MAX;
use studio_core::{ChannelField, ChannelId, ChannelKind, ChannelParam, Edit, ProcessorKey};
use studio_state::{AppState, ProjectEvent};

use studio_ui::{Lcd, LcdSize, theme};

use super::channel_row::{change_route, knob};
use super::config::*;
use super::types::{apply, batch, pan, volume};
use super::voice_settings::{
    arp_section, children_section, loop_section, midi_out_section, misc_section, time_section,
};
use crate::param_editor::ParamEditor;

/// Opens the settings of `id`: the plugin editor of an instrument channel,
/// otherwise the channel settings dialog.
pub fn open_channel_settings(id: ChannelId, window: &mut Window, cx: &mut App) {
    let Some(channel) = AppState::global(cx).project.read(cx).project().channel(id) else {
        return;
    };
    let title = channel.name.clone();
    if matches!(channel.kind, ChannelKind::Instrument { .. }) {
        ParamEditor::open(ProcessorKey::Channel(id), title, window, cx);
        return;
    }
    open_settings_dialog(id, window, cx);
}

/// Opens the channel settings dialog of `id`, whatever its kind.
pub(super) fn open_settings_dialog(id: ChannelId, window: &mut Window, cx: &mut App) {
    let Some(channel) = AppState::global(cx).project.read(cx).project().channel(id) else {
        return;
    };
    let title = channel.name.clone();
    let settings = cx.new(|cx| ChannelSettings::new(id, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .title(title.clone())
            .w(px(SETTINGS_WIDTH))
            .child(settings.clone())
    });
}

/// Volume, pan, routing, sample or children, root key, and the voice rules
/// of a channel.
pub(super) struct ChannelSettings {
    channel: ChannelId,
    _subscription: Subscription,
}

impl ChannelSettings {
    pub(super) fn new(channel: ChannelId, cx: &mut Context<Self>) -> Self {
        let project = AppState::global(cx).project.clone();
        Self {
            channel,
            _subscription: cx.subscribe(&project, |_, _, event, cx| {
                if !matches!(event, ProjectEvent::Saved) {
                    cx.notify();
                }
            }),
        }
    }
}

impl Render for ChannelSettings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme(cx).colors;
        let id = self.channel;
        let project = AppState::global(cx).project.read(cx).project();
        let Some(channel) = project.channel(id).cloned() else {
            return div();
        };
        let sample = match channel.kind {
            ChannelKind::Sampler { sample, .. } => sample,
            ChannelKind::AudioClip { sample } => Some(sample),
            ChannelKind::Instrument { .. } | ChannelKind::Layer { .. } => None,
        }
        .and_then(|sample| project.sample(sample))
        .and_then(|sample| sample.path.file_name())
        .map_or_else(
            || SETTINGS_NO_SAMPLE.to_owned(),
            |name| name.to_string_lossy().into_owned(),
        );
        let source = match &channel.kind {
            ChannelKind::Layer { children } => {
                children_section(id, project, children, colors.text_muted).into_any_element()
            }
            ChannelKind::Instrument { .. } => div().into_any_element(),
            ChannelKind::Sampler { .. } | ChannelKind::AudioClip { .. } => div()
                .flex()
                .gap(px(GAP))
                .child(div().text_color(colors.text_muted).child(SETTINGS_SAMPLE))
                .child(div().truncate().child(sample))
                .into_any_element(),
        };
        let route = Lcd::new("settings-route", channel.mixer_track.0.to_string().into())
            .tip(MIXER_TRACK)
            .min_chars(2)
            .size(LcdSize::Compact)
            .on_drag(move |delta, _, cx| change_route(id, delta, cx))
            .on_step(move |delta, _, cx| change_route(id, delta, cx));
        let muted = colors.text_muted;
        let controls = div()
            .flex()
            .items_end()
            .gap(px(SETTINGS_CONTROL_GAP))
            .child(captioned(
                knob(
                    id,
                    &channel.kind,
                    ChannelParam::Pan,
                    (pan(channel.pan) + 1.0) / 2.0,
                ),
                PAN,
                muted,
            ))
            .child(captioned(
                knob(
                    id,
                    &channel.kind,
                    ChannelParam::Volume,
                    volume(channel.volume) / CHANNEL_VOLUME_MAX,
                ),
                VOLUME,
                muted,
            ))
            .child(captioned(route, SETTINGS_TRACK_CAPTION, muted));
        let controls = match channel.kind {
            ChannelKind::Sampler { root_key, .. } => controls.child(captioned(
                Lcd::new("settings-root", root_key.to_string().into())
                    .tip(SETTINGS_ROOT_KEY)
                    .min_chars(ROOT_KEY_CHARS)
                    .size(LcdSize::Compact)
                    .on_drag(move |delta, _, cx| change_root_key(id, delta, cx))
                    .on_step(move |delta, _, cx| change_root_key(id, delta, cx)),
                SETTINGS_ROOT_KEY,
                muted,
            )),
            ChannelKind::AudioClip { .. }
            | ChannelKind::Instrument { .. }
            | ChannelKind::Layer { .. } => controls,
        };
        div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .text_sm()
            .text_color(colors.text)
            .child(source)
            .child(controls)
            .child(loop_section(
                id,
                channel.loop_steps,
                project.time_signature,
                muted,
            ))
            // A layer plays no notes itself; its children's rules apply.
            .when(!matches!(channel.kind, ChannelKind::Layer { .. }), |this| {
                this.child(misc_section(id, channel.voice, muted))
                    .child(time_section(id, channel.voice, muted))
                    .child(arp_section(id, channel.voice, muted))
            })
            .when(
                matches!(channel.kind, ChannelKind::Instrument { .. }),
                |this| this.child(midi_out_section(id, channel.voice, muted)),
            )
    }
}

/// A control with its name under it, as FL captions the channel settings
/// knobs.
pub(super) fn captioned(
    control: impl IntoElement,
    caption: &'static str,
    color: Hsla,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(SETTINGS_CAPTION_GAP))
        .child(control)
        .child(div().text_xs().text_color(color).child(caption))
}

fn change_root_key(id: ChannelId, delta: i32, cx: &mut App) {
    let project = AppState::global(cx).project.read(cx).project();
    let Some(ChannelKind::Sampler { sample, root_key }) =
        project.channel(id).map(|channel| channel.kind.clone())
    else {
        return;
    };
    let key = i32::from(root_key)
        .saturating_add(delta)
        .clamp(0, i32::from(MIDI_MAX));
    let Ok(key) = u8::try_from(key) else { return };
    if key != root_key {
        apply(
            batch(
                SET_ROOT_KEY,
                vec![Edit::SetChannel {
                    id,
                    field: ChannelField::Kind(ChannelKind::Sampler {
                        sample,
                        root_key: key,
                    }),
                }],
            ),
            cx,
        );
    }
}
