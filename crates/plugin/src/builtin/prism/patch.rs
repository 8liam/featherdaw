//! Parameter values turned into what the voices read while rendering.

use super::config::*;
use super::envelope::{Shape, bend_factor};
use super::params::*;
use crate::builtin::instrument::{PitchEnv, ratio};

#[derive(Clone, Copy, Default)]
pub(super) struct OscPatch {
    pub(super) on: bool,
    pub(super) table: usize,
    pub(super) position: f64,
    pub(super) warp_mode: usize,
    pub(super) warp: f64,
    /// Offset from the note in semitones.
    pub(super) semitones: f64,
    pub(super) level: f64,
    pub(super) unison: usize,
    /// Frequency ratio of each unison voice.
    pub(super) ratios: [f64; MAX_UNISON],
    /// Left and right gain of each unison voice.
    pub(super) gains: [[f64; 2]; MAX_UNISON],
    pub(super) phase: f64,
    pub(super) random: f64,
    /// Inputs of the unison spread, kept so modulation can rebuild it.
    pub(super) pan: f64,
    pub(super) spread: f64,
    pub(super) detune: f64,
    /// Place of each unison voice, -1.0 to 1.0.
    pub(super) places: [f64; MAX_UNISON],
    /// Normalized level of each unison voice.
    pub(super) levels: [f64; MAX_UNISON],
    /// Detune of each unison voice in cents per unit of detune.
    pub(super) cents: [f64; MAX_UNISON],
}

impl OscPatch {
    /// Rebuilds the unison ratios and gains for modulated detune and pan.
    pub(super) fn spread_into(
        &self,
        detune: f64,
        pan: f64,
        ratios: &mut [f64; MAX_UNISON],
        gains: &mut [[f64; 2]; MAX_UNISON],
    ) {
        for index in 0..self.unison {
            ratios[index] = ratio(self.cents[index] * detune / CENTS_PER_SEMITONE);
            let pan = (pan + self.places[index] * self.spread).clamp(-1.0, 1.0);
            let level = self.levels[index];
            gains[index] = [level * (1.0 - pan).sqrt(), level * (1.0 + pan).sqrt()];
        }
    }
}

impl OscPatch {
    fn new(params: &[f64; PARAM_COUNT], base: usize, curve: usize, range: f64) -> Self {
        let get = |offset: usize| params[base + offset];
        let unison = (get(OSC_UNISON) as usize).clamp(1, MAX_UNISON);
        let (detune, blend, spread, pan) = (
            get(OSC_DETUNE),
            get(OSC_BLEND),
            get(OSC_SPREAD),
            get(OSC_PAN),
        );
        let mut patch = Self {
            on: get(OSC_ON) > 0.0,
            table: get(OSC_TABLE) as usize,
            position: get(OSC_POSITION),
            warp_mode: get(OSC_WARP_MODE) as usize,
            warp: get(OSC_WARP),
            semitones: get(OSC_OCTAVE) * SEMITONES_PER_OCTAVE
                + get(OSC_SEMI)
                + get(OSC_FINE) / CENTS_PER_SEMITONE,
            level: get(OSC_LEVEL),
            unison,
            phase: get(OSC_PHASE),
            random: get(OSC_RANDOM),
            pan,
            spread,
            detune,
            ..Self::default()
        };
        // The wide curves keep their reach relative to the linear range.
        let wide = range / UNISON_MAX_CENTS * UNISON_WIDE_CENTS;
        let middle = (unison - 1) as f64 / 2.0;
        let mut levels = [0.0; MAX_UNISON];
        let mut power = 0.0;
        for (index, level) in levels.iter_mut().enumerate().take(unison) {
            let center = (index as f64 - middle).abs() < 1.0;
            *level = if unison == 1 || center {
                1.0 - 0.5 * blend
            } else {
                blend
            };
            power += *level * *level;
        }
        let normalize = 1.0 / power.sqrt().max(f64::EPSILON);
        for index in 0..unison {
            let place = if unison > 1 {
                index as f64 / middle - 1.0
            } else {
                0.0
            };
            let cents = match curve {
                DETUNE_EXPONENTIAL => place * place.abs() * detune * wide,
                DETUNE_SUPERSAW => place.signum() * supersaw(place.abs()) * detune * wide,
                _ => place * detune * range,
            };
            patch.cents[index] = match curve {
                DETUNE_EXPONENTIAL => place * place.abs() * wide,
                DETUNE_SUPERSAW => place.signum() * supersaw(place.abs()) * wide,
                _ => place * range,
            };
            patch.places[index] = place;
            patch.ratios[index] = ratio(cents / CENTS_PER_SEMITONE);
            let pan = (pan + place * spread).clamp(-1.0, 1.0);
            let level = levels[index] * normalize;
            patch.levels[index] = level;
            patch.gains[index] = [level * (1.0 - pan).sqrt(), level * (1.0 + pan).sqrt()];
        }
        patch
    }
}

/// The supersaw curve's detune share at `place` (0 centre, 1 outermost).
fn supersaw(place: f64) -> f64 {
    let steps = (SUPERSAW_SPACING.len() - 1) as f64;
    let at = place.clamp(0.0, 1.0) * steps;
    let index = (at as usize).min(SUPERSAW_SPACING.len() - 2);
    let fraction = at - index as f64;
    SUPERSAW_SPACING[index] + (SUPERSAW_SPACING[index + 1] - SUPERSAW_SPACING[index]) * fraction
}

#[derive(Clone, Copy, Default)]
pub(super) struct FilterPatch {
    pub(super) on: bool,
    pub(super) kind: usize,
    pub(super) cutoff: f64,
    pub(super) resonance: f64,
    pub(super) drive: f64,
    pub(super) key: f64,
    /// Wet share; 1.0 is the filter alone.
    pub(super) mix: f64,
    pub(super) pan: f64,
    pub(super) fat: f64,
}

#[derive(Clone, Copy, Default)]
pub(super) struct LfoPatch {
    pub(super) shape: usize,
    pub(super) hz: f64,
    pub(super) sync: bool,
    pub(super) beats: f64,
    pub(super) retrigger: bool,
    pub(super) mode: usize,
    /// Fade-in after the delay, in frames.
    pub(super) rise: f64,
    /// Silence after each note before the LFO starts, in frames.
    pub(super) delay: f64,
    /// Smoothing time, in milliseconds.
    pub(super) smooth_ms: f64,
    /// Start phase, in cycles.
    pub(super) phase: f64,
}

impl LfoPatch {
    /// Restarts at each note.
    pub(super) fn restarts(&self) -> bool {
        self.retrigger || self.mode != LFO_FREE
    }

    /// Needs per-voice shaping beyond the plain wave.
    pub(super) fn shaped(&self) -> bool {
        self.mode == LFO_ENVELOPE || self.rise > 0.0 || self.delay > 0.0 || self.smooth_ms > 0.0
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct ModRow {
    pub(super) source: usize,
    pub(super) dest: usize,
    pub(super) amount: f64,
    /// A second source that scales the first; 0 is off.
    pub(super) aux: usize,
    /// Bend factor of the source; 0.0 is straight.
    pub(super) bend: f64,
    /// Read 0.0 to 1.0 as -1.0 to 1.0.
    pub(super) bipolar: bool,
}

pub(super) struct Patch {
    pub(super) osc: [OscPatch; OSCILLATORS],
    pub(super) sub_on: bool,
    pub(super) sub_shape: usize,
    pub(super) sub_ratio: f64,
    pub(super) sub_level: f64,
    pub(super) noise_on: bool,
    pub(super) noise_coef: f64,
    pub(super) noise_level: f64,
    pub(super) sub_pan: f64,
    pub(super) noise_pan: f64,
    /// Noise sample rate as a share of the output rate, before key tracking.
    pub(super) noise_rate: f64,
    pub(super) noise_key: f64,
    pub(super) filters: [FilterPatch; FILTERS],
    pub(super) parallel: bool,
    /// Route of A, B, C, the sub and the noise.
    pub(super) routes: [usize; ROUTE_SOURCES],
    /// Some source leaves the default route.
    pub(super) routed: bool,
    pub(super) envs: [Shape; ENVELOPES],
    /// Envelope times, hold and curves, for modulated rebuilds.
    pub(super) env_times: [[f64; 4]; ENVELOPES],
    pub(super) env_holds: [f64; ENVELOPES],
    pub(super) env_curves: [[f64; 3]; ENVELOPES],
    pub(super) lfos: [LfoPatch; LFOS],
    pub(super) mods: [ModRow; MOD_SLOTS],
    pub(super) macros: [f64; MACROS],
    pub(super) mod_wheel: f64,
    pub(super) aftertouch: f64,
    pub(super) pitch_env: PitchEnv,
    pub(super) glide_step: f64,
    /// 0.0 slides at a steady rate, 1.0 eases in exponentially.
    pub(super) glide_curve: f64,
    pub(super) legato: bool,
    pub(super) always_glide: bool,
    /// Master tuning in semitones.
    pub(super) tune: f64,
    pub(super) velocity: f64,
    pub(super) level: f64,
    pub(super) rate: f64,
}

impl Patch {
    pub(super) fn new(params: &[f64; PARAM_COUNT], rate: f64) -> Self {
        let color = params[NOISE_COLOR];
        let routes: [usize; ROUTE_SOURCES] =
            std::array::from_fn(|index| params[ROUTE + index] as usize);
        let env_times: [[f64; 4]; ENVELOPES] =
            ENV.map(|base| std::array::from_fn(|i| params[base + i]));
        let env_holds = ENV_HOLD.map(|id| params[id]);
        let env_curves = ENV_CURVE.map(|base| std::array::from_fn(|i| params[base + i]));
        Self {
            osc: std::array::from_fn(|index| {
                OscPatch::new(
                    params,
                    OSC[index],
                    params[DETUNE_CURVE[index]] as usize,
                    params[DETUNE_RANGE[index]],
                )
            }),
            sub_on: params[SUB_ON] > 0.0,
            sub_shape: params[SUB_SHAPE] as usize,
            sub_ratio: (-params[SUB_OCTAVE]).exp2(),
            sub_level: params[SUB_LEVEL],
            noise_on: params[NOISE_ON] > 0.0,
            noise_coef: NOISE_DARKEST + (1.0 - NOISE_DARKEST) * color * color,
            noise_level: params[NOISE_LEVEL],
            sub_pan: params[SUB_PAN],
            noise_pan: params[NOISE_PAN],
            noise_rate: (-(1.0 - params[NOISE_PITCH]) * NOISE_PITCH_OCTAVES).exp2(),
            noise_key: params[NOISE_KEY],
            filters: std::array::from_fn(|index| {
                let base = FILTER[index];
                let extra = FILTER_EXTRA[index];
                FilterPatch {
                    on: params[base + FILTER_ON] > 0.0,
                    kind: params[base + FILTER_TYPE] as usize,
                    cutoff: params[base + FILTER_CUTOFF],
                    resonance: params[base + FILTER_RESONANCE],
                    drive: params[base + FILTER_DRIVE],
                    key: params[base + FILTER_KEY],
                    mix: params[extra + FILTER_MIX],
                    pan: params[extra + FILTER_PAN],
                    fat: params[extra + FILTER_FAT],
                }
            }),
            parallel: params[ROUTING] > 0.0,
            routes,
            routed: routes.iter().any(|route| *route != ROUTE_BOTH),
            envs: std::array::from_fn(|index| {
                Shape::new(env_times[index], env_holds[index], env_curves[index], rate)
            }),
            env_times,
            env_holds,
            env_curves,
            lfos: std::array::from_fn(|index| {
                let base = LFO[index];
                let extra = LFO_EXTRA[index];
                let division = (params[base + LFO_DIVISION] as usize).min(DIVISION_BEATS.len() - 1);
                LfoPatch {
                    shape: params[base + LFO_SHAPE] as usize,
                    hz: params[base + LFO_RATE],
                    sync: params[base + LFO_SYNC] > 0.0,
                    beats: DIVISION_BEATS[division],
                    retrigger: params[base + LFO_RETRIGGER] > 0.0,
                    mode: params[extra + LFO_MODE] as usize,
                    rise: params[extra + LFO_RISE] * 0.001 * rate,
                    delay: params[extra + LFO_DELAY] * 0.001 * rate,
                    smooth_ms: params[extra + LFO_SMOOTH]
                        * params[extra + LFO_SMOOTH]
                        * LFO_SMOOTH_MS,
                    phase: params[extra + LFO_PHASE],
                }
            }),
            mods: std::array::from_fn(|index| {
                let base = MOD[index];
                let extra = MOD_EXTRA[index];
                let curve = params[extra + MOD_CURVE];
                ModRow {
                    source: params[base + MOD_SOURCE] as usize,
                    dest: params[base + MOD_DEST] as usize,
                    amount: params[base + MOD_AMOUNT],
                    aux: params[extra + MOD_AUX] as usize,
                    bend: if curve == 0.0 {
                        0.0
                    } else {
                        bend_factor(curve)
                    },
                    bipolar: params[extra + MOD_BIPOLAR] > 0.0,
                }
            }),
            macros: std::array::from_fn(|index| params[MACRO + index]),
            mod_wheel: params[MOD_WHEEL],
            aftertouch: params[AFTERTOUCH],
            pitch_env: PitchEnv::new(std::array::from_fn(|i| params[PITCH_ENV + i]), rate),
            glide_step: 1.0 / (params[GLIDE] * 0.001 * rate).max(1.0),
            glide_curve: params[GLIDE_CURVE],
            legato: params[LEGATO] > 0.0,
            always_glide: params[ALWAYS_GLIDE] > 0.0,
            tune: params[MASTER_TUNE] / CENTS_PER_SEMITONE,
            velocity: params[VELOCITY],
            level: params[LEVEL],
            rate,
        }
    }
}

/// An LFO's value, -1.0 to 1.0, after `cycles` whole and partial cycles.
pub(super) fn lfo_value(shape: usize, cycles: f64) -> f64 {
    let phase = cycles - cycles.floor();
    match shape {
        LFO_TRIANGLE => 1.0 - 4.0 * (phase - 0.5).abs(),
        LFO_SAW_UP => 2.0 * phase - 1.0,
        LFO_SAW_DOWN => 1.0 - 2.0 * phase,
        LFO_SQUARE => {
            if phase < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        LFO_RANDOM => hash(cycles.floor() as i64),
        LFO_SMOOTH_RANDOM => {
            let from = hash(cycles.floor() as i64);
            let to = hash(cycles.floor() as i64 + 1);
            let eased = 0.5 - 0.5 * (phase * std::f64::consts::PI).cos();
            from + (to - from) * eased
        }
        _ if shape >= LFO_GATE && shape < LFO_SHAPE_LABELS.len() => {
            gate(GATE_PATTERNS[shape - LFO_GATE], phase)
        }
        _ => match LFO_STEPS.iter().find(|(index, _)| *index == shape) {
            Some(&(_, levels)) => (phase * levels).floor() / (levels - 1.0) * 2.0 - 1.0,
            None => (phase * std::f64::consts::TAU).sin(),
        },
    }
}

/// A gate pattern at `phase`: 0.0 on open steps, -1.0 on closed ones, with
/// a short ramp into each change.
fn gate(pattern: u16, phase: f64) -> f64 {
    let level = |step: usize| {
        if pattern >> (step % GATE_STEPS) & 1 == 1 {
            0.0
        } else {
            -1.0
        }
    };
    let at = phase * GATE_STEPS as f64;
    let step = (at as usize).min(GATE_STEPS - 1);
    let (current, next) = (level(step), level(step + 1));
    let ramp = (at - step as f64 - (1.0 - GATE_EDGE)) / GATE_EDGE;
    if ramp > 0.0 {
        current + (next - current) * ramp.min(1.0)
    } else {
        current
    }
}

/// A repeatable value from -1.0 to 1.0 for an integer.
pub(super) fn hash(value: i64) -> f64 {
    let mut x = value as u64 ^ 0x9e37_79b9_7f4a_7c15;
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^= x >> 31;
    (x >> 11) as f64 / (1_u64 << 53) as f64 * 2.0 - 1.0
}
