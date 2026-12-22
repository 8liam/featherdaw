//! Cuts audio into a Loop Slicer channel.

use std::ops::RangeInclusive;

use studio_analysis::config::NATIVE_SAMPLE_RATE;
use studio_analysis::mono;
use studio_analysis::slices::{Segment, describe_segments};
use studio_core::{Channel, ChannelId, Edit, EditError, MixerTrackIndex, ProcessorKey, Project};
use studio_plugin::builtin::{
    SLICER_CHOP_MODE, SLICER_ID, SliceKey, SliceSettings, SlicerLoop, set_slice_settings,
    slicer_base_key,
};
use studio_plugin::{ProcessorConfig, ProcessorId};

use super::analyze::rounded;
use super::config::*;
use super::cut::cut_buffer;
use super::source::{resolve, stem};
use super::types::{ChopAudioSpec, ChopSliceView, SliceEditSpec, SliceKeysSpec};
use crate::apply::{Applied, apply_edits, slice_setting};
use crate::error::ControlError;
use crate::view::Response;

/// A chop worked out from the audio, ready to apply.
#[derive(Debug, Clone, PartialEq)]
pub struct ChopPlan {
    layout: SlicerLoop,
    segments: Vec<Segment>,
    settings: Vec<SliceSettings>,
    keys: SliceKeysSpec,
    keep_formants: bool,
    channel: Option<ChannelId>,
    name: String,
    mixer_track: MixerTrackIndex,
    bpm: Option<f64>,
}

/// Decodes the audio `spec` names and works out its slices. Changes nothing.
/// Blocking.
pub fn plan_chop(project: &Project, spec: &ChopAudioSpec) -> Result<ChopPlan, ControlError> {
    let mixer_track = spec.mixer_track.unwrap_or(MixerTrackIndex::MASTER);
    match spec.channel {
        Some(channel) => {
            slicer_config(project, channel)?;
        }
        None => check_route(project, mixer_track)?,
    }
    let source = resolve(project, &spec.source)?;
    let buffer = studio_media::decode_file(&source.path, NATIVE_SAMPLE_RATE)?;
    let samples = mono(&buffer);
    let cut = cut_buffer(project, &buffer, &samples, source.window, &spec.slicing)?;
    let spans: Vec<(u64, u64)> = cut
        .spans
        .iter()
        .map(|span| (span.start, span.end))
        .collect();
    let layout = SlicerLoop::new(&source.path, cut.sample_rate, cut.frames, &[]).with_spans(&spans);
    let mut settings = vec![SliceSettings::default(); layout.starts.len()];
    for (index, edit) in spec.slices.iter().enumerate() {
        change(&mut settings, edit).map_err(|error| match error {
            ControlError::Invalid(invalid) => invalid.at(SLICES_FIELD, index).into(),
            error => error,
        })?;
    }
    // Pitches are only looked for when the keys need them.
    let segments = match spec.keys {
        SliceKeysSpec::Chromatic => Vec::new(),
        SliceKeysSpec::Pitch => describe_segments(&samples, cut.sample_rate, &cut.spans),
    };
    Ok(ChopPlan {
        layout,
        segments,
        settings,
        keys: spec.keys,
        keep_formants: spec.keep_formants,
        channel: spec.channel,
        name: spec
            .name
            .clone()
            .unwrap_or_else(|| format!("{} {CHOP_NAME_SUFFIX}", stem(&source.path))),
        mixer_track,
        bpm: cut.bpm,
    })
}

impl ChopPlan {
    /// Loads the slices into the channel, or into a new one, as one undo
    /// step. A reloaded slicer keeps its base key, envelope and level and
    /// loses its old slice settings.
    pub fn apply(&self, project: &mut Project) -> Result<Applied, ControlError> {
        let mut config = match self.channel {
            Some(channel) => slicer_config(project, channel)?.clone(),
            None => ProcessorConfig::new(ProcessorId::new(SLICER_ID)),
        };
        let base = slicer_base_key(&config.state);
        let mut layout = self.layout.clone();
        if self.keys == SliceKeysSpec::Pitch {
            layout.keys = pitch_keys(&self.segments, base);
        }
        set_slice_settings(&mut config.state, &self.settings);
        config
            .state
            .set_param(SLICER_CHOP_MODE, self.keep_formants.then_some(1.0));
        config.state.blob = layout.blob();
        let (channel, edit) = match self.channel {
            Some(channel) => (
                channel,
                Edit::SetProcessor {
                    target: ProcessorKey::Channel(channel),
                    config,
                },
            ),
            None => {
                check_route(project, self.mixer_track)?;
                let id = project.allocate_channel_id();
                let mut channel = Channel::instrument(id, self.name.clone(), config);
                channel.mixer_track = self.mixer_track;
                let index = project.channels.len();
                (id, Edit::AddChannel { channel, index })
            }
        };
        let response = Response::AudioChopped {
            channel,
            slices: views(&layout, base),
            bpm: self.bpm,
        };
        apply_edits(project, CHOP_LABEL, vec![edit], response)
    }
}

fn views(layout: &SlicerLoop, base: u8) -> Vec<ChopSliceView> {
    let seconds = |frame: u64| rounded(frame as f64 / f64::from(layout.sample_rate), SECS_SCALE);
    (0..layout.starts.len())
        .map(|slice| ChopSliceView {
            start: seconds(layout.starts[slice]),
            end: seconds(layout.slice_end(slice)),
            key: layout.key_of(base, slice, 0),
        })
        .collect()
}

fn check_route(project: &Project, track: MixerTrackIndex) -> Result<(), EditError> {
    match project.mixer_track(track) {
        Some(_) => Ok(()),
        None => Err(EditError::MixerTrackOutOfRange(track)),
    }
}

fn slicer_config(project: &Project, channel: ChannelId) -> Result<&ProcessorConfig, EditError> {
    project
        .channel(channel)
        .ok_or(EditError::ChannelNotFound(channel))?
        .processor()
        .filter(|config| config.processor.as_str() == SLICER_ID)
        .ok_or(EditError::WrongInstrument(channel, SLICER_ID))
}

/// Applies one slice edit to the slices it names.
fn change(settings: &mut [SliceSettings], edit: &SliceEditSpec) -> Result<(), ControlError> {
    let count = settings.len();
    let chosen = match edit.slice {
        Some(slice) => settings
            .get_mut(slice)
            .map(std::slice::from_mut)
            .ok_or(EditError::NoSuchSlice(slice, count))?,
        None => settings,
    };
    let checked = |value: Option<f64>, (name, range): (&'static str, RangeInclusive<f64>)| {
        value
            .map(|value| slice_setting(name, value, range))
            .transpose()
    };
    let semitones = checked(edit.semitones, SEMITONES)?;
    let cents = checked(edit.cents, FINE_CENTS)?;
    let formant = checked(edit.formant, FORMANT)?;
    let stretch = checked(edit.stretch, STRETCH)?;
    let gain = checked(edit.gain, GAIN)?;
    let fade_in = checked(edit.fade_in_ms, FADE_IN)?;
    let fade_out = checked(edit.fade_out_ms, FADE_OUT)?;
    for slice in chosen {
        *slice = SliceSettings {
            reverse: edit.reverse.unwrap_or(slice.reverse),
            semitones: semitones.unwrap_or(slice.semitones),
            cents: cents.unwrap_or(slice.cents),
            formant: formant.unwrap_or(slice.formant),
            stretch: stretch.unwrap_or(slice.stretch),
            gain: gain.unwrap_or(slice.gain),
            fade_in_ms: fade_in.unwrap_or(slice.fade_in_ms),
            fade_out_ms: fade_out.unwrap_or(slice.fade_out_ms),
        };
    }
    Ok(())
}

/// A key map that puts every pitched slice on its own note, tuned to it. A
/// second slice on a note goes to the nearest free key, tuned to that. The
/// rest follow above the highest, as recorded.
fn pitch_keys(segments: &[Segment], base: u8) -> Vec<SliceKey> {
    let mut taken = [false; (MAX_KEY + 1) as usize];
    let mut keys = Vec::with_capacity(segments.len());
    let mut add = |slice: usize, key: i32, cents: i32| {
        if let Ok(offset) = i8::try_from(key - i32::from(base)) {
            keys.push(SliceKey {
                offset,
                slice: slice as u8,
                cents,
            });
        }
    };
    let mut highest = None;
    for (slice, segment) in segments.iter().enumerate() {
        let Some(pitch) = &segment.pitch else {
            continue;
        };
        let note = i32::from(pitch.midi);
        let free = (0..=MAX_KEY)
            .filter(|key| !taken[*key as usize])
            .min_by_key(|key| (key - note).abs());
        if let Some(key) = free {
            taken[key as usize] = true;
            highest = highest.max(Some(key));
            add(
                slice,
                key,
                (key - note) * CENTS - pitch.cents.round() as i32,
            );
        }
    }
    let first = highest.map_or(i32::from(base), |key| key + 1);
    let mut free = (first..=MAX_KEY)
        .chain((0..first).rev())
        .filter(|key| !taken[*key as usize])
        .collect::<Vec<_>>()
        .into_iter();
    for (slice, segment) in segments.iter().enumerate() {
        if segment.pitch.is_none()
            && let Some(key) = free.next()
        {
            add(slice, key, 0);
        }
    }
    keys
}
