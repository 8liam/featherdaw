//! Range checks that mirror what loading a project accepts, so a project
//! built through commands always saves and loads back.

use std::ops::RangeInclusive;

use studio_core::{
    CHANNEL_VOLUME_MAX, ChannelId, MIXER_SEND_LEVEL_MAX, MixerTrackIndex, NOTE_COLOR_GROUPS,
    NoteColor, PatternId, PlaylistTrackId, Project, STEREO_SEPARATION_MAX, STEREO_SEPARATION_MIN,
    Tick,
};
use studio_core::{TEMPO_MAX, TEMPO_MIN};
use studio_project::config::MIXER_VOLUME_MAX;

use crate::config::MIDI_KEY_MAX;
use crate::error::{ControlError, Invalid};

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

pub(super) fn tempo(bpm: f64) -> Result<f64, Invalid> {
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
