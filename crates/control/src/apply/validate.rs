//! Range checks that mirror what loading a project accepts, so a project
//! built through commands always saves and loads back.

use std::ops::RangeInclusive;

use studio_core::{
    ARP_GATE_MAX, ARP_GATE_MIN, ARP_RANGE_MAX, ARP_REPEAT_MAX, ARP_TIME_MAX_TICKS,
    ARP_TIME_MIN_TICKS, ArpSettings, CHANNEL_VOLUME_MAX, CUT_GROUP_MAX, ChannelId, ChannelKind,
    MAX_LAYER_CHILDREN, MIXER_SEND_LEVEL_MAX, MixerTrackIndex, NOTE_COLOR_GROUPS,
    NOTE_FINE_PITCH_MAX, NoteColor, PatternId, PlaylistTrackId, Project, SLIDE_MS_MAX,
    STEREO_SEPARATION_MAX, STEREO_SEPARATION_MIN, Tick,
};
use studio_core::{TEMPO_MAX, TEMPO_MIN};
use studio_project::config::MIXER_VOLUME_MAX;

use crate::config::{MAX_SONG_TICKS, MIDI_KEY_MAX};
use crate::error::{ControlError, Invalid};
use crate::model::ArpSpec;

const UNIT: RangeInclusive<f32> = 0.0..=1.0;
const BIPOLAR: RangeInclusive<f32> = -1.0..=1.0;

fn within(value: f32, range: RangeInclusive<f32>, error: Invalid) -> Result<f32, Invalid> {
    if value.is_finite() && range.contains(&value) {
        Ok(value)
    } else {
        Err(error)
    }
}

pub(super) fn channel_volume(value: f32) -> Result<f32, Invalid> {
    within(
        value,
        0.0..=CHANNEL_VOLUME_MAX,
        Invalid::Volume(value, CHANNEL_VOLUME_MAX),
    )
}

pub(super) fn mixer_volume(value: f32) -> Result<f32, Invalid> {
    within(
        value,
        0.0..=MIXER_VOLUME_MAX,
        Invalid::Volume(value, MIXER_VOLUME_MAX),
    )
}

pub(crate) fn tempo(bpm: f64) -> Result<f64, Invalid> {
    if bpm.is_finite() && (TEMPO_MIN..=TEMPO_MAX).contains(&bpm) {
        Ok(bpm)
    } else {
        Err(Invalid::Tempo(bpm))
    }
}

pub(super) fn pan(value: f32) -> Result<f32, Invalid> {
    within(value, BIPOLAR, Invalid::Pan(value))
}

pub(super) fn separation(value: f32) -> Result<f32, Invalid> {
    within(
        value,
        STEREO_SEPARATION_MIN..=STEREO_SEPARATION_MAX,
        Invalid::Separation(value),
    )
}

pub(super) fn velocity(value: f32) -> Result<f32, Invalid> {
    within(value, UNIT, Invalid::Velocity(value))
}

pub(super) fn release(value: f32) -> Result<f32, Invalid> {
    within(value, UNIT, Invalid::Release(value))
}

pub(super) fn modulation(value: f32) -> Result<f32, Invalid> {
    within(value, UNIT, Invalid::Modulation(value))
}

pub(super) fn fine_pitch(value: f32) -> Result<f32, Invalid> {
    within(
        value,
        -NOTE_FINE_PITCH_MAX..=NOTE_FINE_PITCH_MAX,
        Invalid::FinePitch(value),
    )
}

pub(super) fn note_color(value: u8) -> Result<NoteColor, Invalid> {
    if value < NOTE_COLOR_GROUPS {
        Ok(NoteColor(value))
    } else {
        Err(Invalid::NoteColor(value))
    }
}

pub(super) fn mix(value: f32) -> Result<f32, Invalid> {
    within(value, UNIT, Invalid::Mix(value))
}

pub(super) fn send_level(value: f32) -> Result<f32, Invalid> {
    within(
        value,
        0.0..=MIXER_SEND_LEVEL_MAX,
        Invalid::SendLevel(value, MIXER_SEND_LEVEL_MAX),
    )
}

pub(super) fn point_value(value: f32) -> Result<f32, Invalid> {
    within(value, UNIT, Invalid::PointValue(value))
}

pub(super) fn tension(value: f32) -> Result<f32, Invalid> {
    within(value, BIPOLAR, Invalid::Tension(value))
}

pub(super) fn key(value: u8) -> Result<u8, Invalid> {
    if value <= MIDI_KEY_MAX {
        Ok(value)
    } else {
        Err(Invalid::Key(value))
    }
}

pub(super) fn length(value: Tick) -> Result<Tick, Invalid> {
    if value.0 == 0 {
        Err(Invalid::ZeroLength)
    } else {
        Ok(value)
    }
}

/// Checks that something starting at `start` and lasting `length` ends
/// inside the longest song.
pub(super) fn song_end(start: Tick, length: Tick) -> Result<(), Invalid> {
    let end = start.0.saturating_add(length.0);
    if end <= MAX_SONG_TICKS {
        Ok(())
    } else {
        Err(Invalid::PastSongEnd(end))
    }
}

pub(super) fn count(len: usize, max: usize) -> Result<(), Invalid> {
    if len > max {
        Err(Invalid::TooMany(len, max))
    } else {
        Ok(())
    }
}

pub(super) fn mixer_track(project: &Project, index: MixerTrackIndex) -> Result<(), ControlError> {
    project
        .mixer_track(index)
        .map(|_| ())
        .ok_or(studio_core::EditError::MixerTrackOutOfRange(index).into())
}

pub(super) fn channel(
    project: &Project,
    id: ChannelId,
) -> Result<&studio_core::Channel, ControlError> {
    project
        .channel(id)
        .ok_or(studio_core::EditError::ChannelNotFound(id).into())
}

pub(super) fn pattern(
    project: &Project,
    id: PatternId,
) -> Result<&studio_core::Pattern, ControlError> {
    project
        .pattern(id)
        .ok_or(studio_core::EditError::PatternNotFound(id).into())
}

pub(super) fn track(project: &Project, id: PlaylistTrackId) -> Result<(), ControlError> {
    project
        .track(id)
        .map(|_| ())
        .ok_or(studio_core::EditError::TrackNotFound(id).into())
}

fn voice_range<T: Into<f64> + Copy + PartialOrd>(
    name: &'static str,
    value: T,
    min: T,
    max: T,
) -> Result<T, Invalid> {
    let wide: f64 = value.into();
    if wide.is_finite() && value >= min && value <= max {
        Ok(value)
    } else {
        Err(Invalid::VoiceSetting {
            name,
            value: wide,
            min: min.into(),
            max: max.into(),
        })
    }
}

pub(super) fn cut_group(name: &'static str, group: u8) -> Result<u8, Invalid> {
    voice_range(name, group, 0, CUT_GROUP_MAX)
}

pub(super) fn slide_ms(ms: f32) -> Result<f32, Invalid> {
    voice_range("slide_ms", ms, 0.0, SLIDE_MS_MAX)
}

/// A channel loop length, 1 to `MAX_LOOP_STEPS`.
pub(super) fn loop_steps(steps: Option<u32>) -> Result<Option<u32>, Invalid> {
    match steps {
        Some(steps) if !(1..=studio_core::MAX_LOOP_STEPS).contains(&steps) => {
            Err(Invalid::LoopSteps(steps))
        }
        steps => Ok(steps),
    }
}

/// A channel filter group name, trimmed; blank is unsorted.
pub(super) fn channel_group(group: Option<String>) -> Result<Option<String>, Invalid> {
    let Some(group) = group else {
        return Ok(None);
    };
    let group = group.trim();
    if group.is_empty() {
        return Ok(None);
    }
    if group.chars().count() > studio_core::MAX_CHANNEL_GROUP_CHARS {
        return Err(Invalid::ChannelGroup);
    }
    Ok(Some(group.to_owned()))
}

/// A random step density, 0 to 1.
pub(super) fn step_density(density: f32) -> Result<f32, Invalid> {
    if (0.0..=1.0).contains(&density) {
        Ok(density)
    } else {
        Err(Invalid::StepDensity(density))
    }
}

pub(super) fn swing_mix(mix: f32) -> Result<f32, Invalid> {
    voice_range("swing_mix", mix, 0.0, 1.0)
}

pub(super) fn time_shift(shift: f32) -> Result<f32, Invalid> {
    voice_range("time_shift", shift, 0.0, 1.0)
}

/// Arpeggiator settings with the given fields changed and checked.
pub(super) fn arp(current: ArpSettings, spec: ArpSpec) -> Result<ArpSettings, Invalid> {
    let mut arp = current;
    if let Some(direction) = spec.direction {
        arp.direction = direction.into();
    }
    if let Some(range) = spec.range {
        arp.range = voice_range("arp range", range, 1, ARP_RANGE_MAX)?;
    }
    if let Some(ticks) = spec.time_ticks {
        arp.time_ticks = voice_range(
            "arp time_ticks",
            ticks,
            ARP_TIME_MIN_TICKS,
            ARP_TIME_MAX_TICKS,
        )?;
    }
    if let Some(gate) = spec.gate {
        arp.gate = voice_range("arp gate", gate, ARP_GATE_MIN, ARP_GATE_MAX)?;
    }
    if let Some(repeat) = spec.repeat {
        arp.repeat = voice_range("arp repeat", repeat, 1, ARP_REPEAT_MAX)?;
    }
    if let Some(chord) = spec.chord {
        arp.chord = chord.into();
    }
    Ok(arp)
}

/// Children for the layer channel `layer`: existing, distinct channels that
/// are not layers, at most `MAX_LAYER_CHILDREN`.
pub(super) fn layer_children(
    project: &Project,
    layer: ChannelId,
    children: Vec<ChannelId>,
) -> Result<Vec<ChannelId>, ControlError> {
    if children.len() > MAX_LAYER_CHILDREN {
        return Err(Invalid::TooMany(children.len(), MAX_LAYER_CHILDREN).into());
    }
    for (index, child) in children.iter().enumerate() {
        let channel = channel(project, *child)?;
        let repeated = children[..index].contains(child);
        if *child == layer || repeated || matches!(channel.kind, ChannelKind::Layer { .. }) {
            return Err(Invalid::LayerChild(child.0).into());
        }
    }
    Ok(children)
}

/// A slicing or chop setting inside its range.
pub(crate) fn slice_setting(
    name: &'static str,
    value: f64,
    range: std::ops::RangeInclusive<f64>,
) -> Result<f64, Invalid> {
    if range.contains(&value) {
        return Ok(value);
    }
    Err(Invalid::SliceSetting {
        name,
        value,
        min: *range.start(),
        max: *range.end(),
    })
}
