//! Continuous mixer controls preview on the engine and commit on release.

use gpui::{App, WeakEntity};
use studio_core::{
    AutomationTarget, DEFAULT_MIXER_VOLUME, DEFAULT_STEREO_SEPARATION, EngineCommand,
    MixerAutomation, MixerParam, MixerTrackField, MixerTrackIndex, STEREO_SEPARATION_MAX,
    STEREO_SEPARATION_MIN,
};
use studio_state::{AppState, ProjectStore};
use studio_ui::{Fader, Knob, KnobSize, format_db, format_pan, labeled};

use crate::automation_menu::{CREATE_AUTOMATION, automation_action, link_action};
use crate::mixer::types::TrackControls;
use crate::mixer::{
    component::edits::apply_field,
    config::{PAN_LABEL, PERCENT, SEPARATION_LABEL, VOLUME_LABEL},
};

fn automate(track: MixerTrackIndex, param: MixerAutomation) -> studio_ui::ContextAction {
    automation_action(
        CREATE_AUTOMATION,
        AutomationTarget::MixerTrack { track, param },
    )
}

fn link(track: MixerTrackIndex, param: MixerAutomation) -> studio_ui::ContextAction {
    link_action(AutomationTarget::MixerTrack { track, param })
}

const MAX_GAIN: f32 = ProjectStore::MIXER_VOLUME_MAX;

/// The volume fader. `strip` shows the dragged value under the fader.
pub(super) fn volume(
    index: MixerTrackIndex,
    volume: f32,
    selected: bool,
    strip: WeakEntity<TrackControls>,
) -> Fader {
    let release = strip.clone();
    Fader::new("fader", volume / MAX_GAIN)
        .selected(selected)
        .label(VOLUME_LABEL)
        .value_text(|value| format_db(value * MAX_GAIN).into())
        .default_value(DEFAULT_MIXER_VOLUME / MAX_GAIN)
        .context_action(automate(index, MixerAutomation::Volume))
        .context_action(link(index, MixerAutomation::Volume))
        .on_change(move |value, _, cx| {
            let gain = value.clamp(0.0, 1.0) * MAX_GAIN;
            send_live(index, MixerParam::Volume, gain, cx);
            let _ = strip.update(cx, |strip, cx| {
                strip.live_volume = Some(gain);
                cx.notify();
            });
            let workspace = AppState::global(cx).workspace.clone();
            workspace.update(cx, |workspace, cx| {
                workspace.set_hint(labeled(VOLUME_LABEL, &format_db(gain)).to_string(), cx);
            });
        })
        .on_commit(move |value, _, cx| {
            let _ = release.update(cx, |strip, cx| {
                strip.live_volume = None;
                cx.notify();
            });
            apply_field(
                index,
                MixerTrackField::Volume(value.clamp(0.0, 1.0) * MAX_GAIN),
                cx,
            );
        })
}

pub(super) fn pan(index: MixerTrackIndex, pan: f32) -> Knob {
    Knob::new("pan", (pan + 1.0) * 0.5)
        .default_value(0.5)
        .bipolar(true)
        .size(KnobSize::Compact)
        .label(PAN_LABEL.into())
        .value_text(|value| format_pan(pan_value(value)).into())
        .context_action(automate(index, MixerAutomation::Pan))
        .context_action(link(index, MixerAutomation::Pan))
        .on_change(move |value, _, cx| {
            send_live(index, MixerParam::Pan, pan_value(value), cx);
        })
        .on_commit(move |value, _, cx| {
            apply_field(index, MixerTrackField::Pan(pan_value(value)), cx);
        })
}

/// Stereo separation: left of centre narrows towards mono, right widens.
/// It has no live engine parameter, so it applies on release.
pub(super) fn separation(index: MixerTrackIndex, separation: f32) -> Knob {
    let span = STEREO_SEPARATION_MAX - STEREO_SEPARATION_MIN;
    Knob::new("separation", (separation - STEREO_SEPARATION_MIN) / span)
        .default_value((DEFAULT_STEREO_SEPARATION - STEREO_SEPARATION_MIN) / span)
        .bipolar(true)
        .size(KnobSize::Compact)
        .label(SEPARATION_LABEL.into())
        .value_text(move |value| format_separation(separation_value(value)).into())
        .on_commit(move |value, _, cx| {
            apply_field(
                index,
                MixerTrackField::StereoSeparation(separation_value(value)),
                cx,
            );
        })
}

fn separation_value(normalized: f32) -> f32 {
    STEREO_SEPARATION_MIN
        + normalized.clamp(0.0, 1.0) * (STEREO_SEPARATION_MAX - STEREO_SEPARATION_MIN)
}

/// Separation as a signed percentage of the full range.
fn format_separation(value: f32) -> String {
    format!("{:+.0}%", value * PERCENT)
}

fn pan_value(normalized: f32) -> f32 {
    normalized.clamp(0.0, 1.0) * 2.0 - 1.0
}

fn send_live(index: MixerTrackIndex, param: MixerParam, value: f32, cx: &mut App) {
    let engine = AppState::global(cx).engine.clone();
    engine.update(cx, |engine, _| {
        engine.send(EngineCommand::SetMixerParam {
            track: index.0,
            param,
            value,
        });
        let automated = match param {
            MixerParam::Volume => Some(MixerAutomation::Volume),
            MixerParam::Pan => Some(MixerAutomation::Pan),
            _ => None,
        };
        if let Some(param) = automated {
            engine.touch_automation(
                AutomationTarget::MixerTrack {
                    track: index,
                    param,
                },
                f64::from(value),
            );
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separation_knob_maps_its_ends_and_centre() {
        assert_eq!(separation_value(0.0), STEREO_SEPARATION_MIN);
        assert_eq!(separation_value(0.5), DEFAULT_STEREO_SEPARATION);
        assert_eq!(separation_value(1.0), STEREO_SEPARATION_MAX);
        assert_eq!(format_separation(-0.5), "-50%");
        assert_eq!(format_separation(1.0), "+100%");
    }
}
