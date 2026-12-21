//! Values read from the parameters once per render, shared by every voice.

use super::config::*;
use super::params::*;
use crate::builtin::dsp::{note_index, synced_rate};
use crate::builtin::instrument::Adsr;

/// One oscillator's settings before modulation.
#[derive(Clone, Copy, Default)]
pub(super) struct OscPatch {
    pub on: bool,
    pub table: usize,
    pub position: f64,
    /// Octave, semitone and fine offset, in semitones.
    pub transpose: f64,
    pub unison: usize,
    pub detune: f64,
    pub spread: f64,
    pub level: f64,
    pub pan: f64,
    pub random_phase: bool,
}

/// One matrix row that does something.
#[derive(Clone, Copy, Default)]
pub(super) struct Route {
    pub source: usize,
    pub dest: usize,
    pub amount: f64,
}

#[derive(Clone, Copy, Default)]
pub(super) struct LfoPatch {
    pub shape: usize,
    /// Cycles per sample.
    pub step: f64,
    pub retrigger: bool,
}

/// Everything a voice reads while rendering.
pub(super) struct Patch {
    pub oscs: [OscPatch; OSCILLATORS],
    pub sub_level: f64,
    pub sub_octaves: f64,
    pub sub_shape: usize,
    pub noise_level: f64,
    pub noise_color: f64,
    pub filter_mode: usize,
    pub filter_24: bool,
    pub cutoff: f64,
    pub resonance: f64,
    pub drive: f64,
    pub key_track: f64,
    pub env_amount: f64,
    pub amp: Adsr,
    pub env2: Adsr,
    pub lfos: [LfoPatch; LFOS],
    pub routes: [Route; MOD_SLOTS],
    pub route_count: usize,
    pub velocity: f64,
    pub rate: f64,
}

impl Patch {
    pub(super) fn new(params: &[f64; PARAM_COUNT], rate: f64, tempo: f64) -> Self {
        let oscs = std::array::from_fn(|index| {
            let field = |offset| params[osc(index, offset)];
            OscPatch {
                on: field(OSC_ON) >= 0.5 && field(OSC_LEVEL) > 0.0,
                table: (field(OSC_TABLE) as usize).min(TABLE_COUNT - 1),
                position: field(OSC_POSITION),
                transpose: field(OSC_OCTAVE) * 12.0 + field(OSC_SEMI) + field(OSC_FINE) / 100.0,
                unison: (field(OSC_UNISON) as usize).clamp(1, MAX_UNISON),
                detune: field(OSC_DETUNE),
                spread: field(OSC_SPREAD),
                level: field(OSC_LEVEL),
                pan: field(OSC_PAN),
                random_phase: field(OSC_RANDOM_PHASE) >= 0.5,
            }
        });
        let adsr = |index: usize| {
            let base = ENV + index * ENV_STRIDE;
            Adsr::new([0, 1, 2, 3].map(|offset| params[base + offset]), rate)
        };
        let lfos = std::array::from_fn(|index| {
            let field = |offset| params[LFO + index * LFO_STRIDE + offset];
            let hz = synced_rate(note_index(field(LFO_SYNC)), tempo, field(LFO_RATE));
            LfoPatch {
                shape: field(LFO_SHAPE) as usize,
                step: hz / rate,
                retrigger: field(LFO_RETRIGGER) >= 0.5,
            }
        });
        let mut routes = [Route::default(); MOD_SLOTS];
        let mut route_count = 0;
        for slot in 0..MOD_SLOTS {
            let field = |offset| params[MOD + slot * MOD_STRIDE + offset];
            let route = Route {
                source: field(MOD_SOURCE) as usize,
                dest: field(MOD_DEST) as usize,
                amount: field(MOD_AMOUNT),
            };
            if route.source != 0 && route.dest != 0 && route.amount != 0.0 {
                routes[route_count] = route;
                route_count += 1;
            }
        }
        Self {
            oscs,
            sub_level: params[SUB_LEVEL],
            sub_octaves: params[SUB_OCTAVE] + 1.0,
            sub_shape: params[SUB_SHAPE] as usize,
            noise_level: params[NOISE_LEVEL],
            noise_color: params[NOISE_COLOR],
            filter_mode: params[FILTER_MODE] as usize,
            filter_24: params[FILTER_SLOPE] as usize == SLOPE_24,
            cutoff: params[FILTER_CUTOFF],
            resonance: params[FILTER_RESONANCE],
            drive: params[FILTER_DRIVE],
            key_track: params[FILTER_KEY],
            env_amount: params[FILTER_ENV],
            amp: adsr(0),
            env2: adsr(1),
            lfos,
            routes,
            route_count,
            velocity: params[VELOCITY],
            rate,
        }
    }

    /// The matrix rows in use.
    pub(super) fn routes(&self) -> &[Route] {
        &self.routes[..self.route_count]
    }
}
