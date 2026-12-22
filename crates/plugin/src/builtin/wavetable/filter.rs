//! One voice filter for one control period: drive, then the shared
//! state-variable filter once or twice.

use super::config::*;
use super::patch::FilterPatch;
use crate::builtin::instrument::{Filter, FilterState, ratio};
use crate::config::CHANNELS;

/// Filter memory: stage, then channel.
pub(super) type Memory = [[FilterState; CHANNELS]; 2];

/// What moves a filter besides its own settings.
#[derive(Clone, Copy)]
pub(super) struct FilterMods {
    /// The voice's key, for key tracking.
    pub key: f64,
    /// Env 2, for the envelope amount.
    pub env: f64,
    pub cutoff: f64,
    /// Semitones the note's MPE timbre moves the cutoff.
    pub brightness: f64,
    pub resonance: f64,
    pub drive: f64,
}

#[derive(Clone, Copy)]
pub(super) struct VoiceFilter {
    mode: usize,
    steep: bool,
    drive: f64,
    drive_gain: f64,
    makeup: f64,
    stages: [Filter; 2],
}

impl VoiceFilter {
    pub(super) fn new(patch: &FilterPatch, mods: FilterMods, rate: f64) -> Self {
        let semitones = (mods.key - KEY_PIVOT) * patch.key_track
            + mods.env * patch.env_amount
            + mods.brightness
            + mods.cutoff * MOD_CUTOFF_SEMITONES;
        let cutoff = (patch.cutoff * ratio(semitones)).clamp(CUTOFF_RANGE.0, CUTOFF_RANGE.1);
        let resonance = (patch.resonance + mods.resonance).clamp(0.0, 1.0);
        let damping = 2.0 - (2.0 - MIN_DAMPING) * resonance;
        let drive = (patch.drive + mods.drive).clamp(0.0, 1.0);
        let drive_gain = 1.0 + (MAX_DRIVE - 1.0) * drive;
        Self {
            mode: patch.mode,
            steep: patch.steep,
            drive,
            drive_gain,
            makeup: 1.0 / drive_gain.sqrt(),
            stages: [
                Filter::new(cutoff, damping, rate),
                Filter::new(cutoff, SECOND_STAGE_DAMPING, rate),
            ],
        }
    }

    #[inline(always)]
    pub(super) fn next(&self, mut input: [f64; CHANNELS], memory: &mut Memory) -> [f64; CHANNELS] {
        if self.drive > 0.0 {
            input =
                input.map(|x| x + self.drive * ((self.drive_gain * x).tanh() * self.makeup - x));
        }
        let [stage_one, stage_two] = memory;
        for (sample, (one, two)) in input.iter_mut().zip(stage_one.iter_mut().zip(stage_two)) {
            *sample = one.next(*sample, self.stages[0], self.mode);
            one.flush(FLUSH);
            if self.steep {
                *sample = two.next(*sample, self.stages[1], self.mode);
                two.flush(FLUSH);
            }
        }
        input
    }
}
