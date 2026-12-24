//! One Prism voice: three wavetable oscillators with unison, sub, noise,
//! two filters, envelopes and per-voice modulation.

use super::super::instrument::VoiceExpression;
use super::config::*;
use super::envelope::{Envelope, Shape, bend};
use super::filter::{Buses, FilterBlock, FilterMods, Filters};
use super::params::{ROUTE_NOISE, ROUTE_SOURCES, ROUTE_SUB};
use super::patch::{OscPatch, Patch, hash, lfo_value};
use super::tables::{TableSet, frame_position, mip_level};
use crate::NoteEvent;
use crate::builtin::instrument::{Noise, hz, oscillator};
use crate::config::CHANNELS;

/// Modulation of one control block, summed from the matrix.
type Destinations = [f64; DESTS];

/// What every voice reads in one control block.
pub(super) struct Shared {
    /// Cycles each LFO has run.
    pub(super) lfo_cycles: [f64; LFOS],
    /// Cycles per frame of each LFO.
    pub(super) lfo_rates: [f64; LFOS],
    /// Pitch bend plus master tune, in semitones.
    pub(super) bend: f64,
    /// The pitch wheel, -1.0 to 1.0.
    pub(super) wheel: f64,
}

pub(super) struct Voice {
    pub(super) note: Option<NoteEvent>,
    pub(super) age: u64,
    pub(super) amp: Envelope,
    envs: [Envelope; ENVELOPES - 1],
    /// Level of each mod envelope at the end of the last control block.
    env_levels: [f64; ENVELOPES - 1],
    /// Level of the amplitude envelope at the end of the last block.
    amp_level: f64,
    velocity: f64,
    random: f64,
    key: f64,
    target: f64,
    glide_distance: f64,
    /// Frames since the pitch envelope last started.
    pitch_clock: f64,
    /// Frames since the note started.
    clock: f64,
    /// Control blocks rendered, for the block random source.
    blocks: u64,
    lfo_offset: [f64; LFOS],
    /// Extra cycles from LFO rate modulation.
    lfo_drift: [f64; LFOS],
    /// Smoothed output of each LFO.
    lfo_smooth: [f64; LFOS],
    phases: [[f64; MAX_UNISON]; OSCILLATORS],
    /// Only the bend is followed.
    pub(super) expression: VoiceExpression,
    sub_phase: f64,
    noise: Noise,
    noise_low: f64,
    /// Phase and value of the pitched (held) noise.
    noise_phase: f64,
    noise_held: f64,
    /// Last mono output of each oscillator, for the FM, AM and RM warps.
    last: [f64; OSCILLATORS],
    filters: Filters,
    /// Modulation of the last block, for macro and rate feedback.
    last_dests: Destinations,
    /// Effect modulation of the last block, read by the effect rack.
    pub(super) fx_mods: [f64; FX_DESTS],
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            note: None,
            expression: VoiceExpression::default(),
            age: 0,
            amp: Envelope::default(),
            envs: [Envelope::default(); ENVELOPES - 1],
            env_levels: [0.0; ENVELOPES - 1],
            amp_level: 0.0,
            velocity: 0.0,
            random: 0.0,
            key: 0.0,
            target: 0.0,
            glide_distance: 0.0,
            pitch_clock: 0.0,
            clock: 0.0,
            blocks: 0,
            lfo_offset: [0.0; LFOS],
            lfo_drift: [0.0; LFOS],
            lfo_smooth: [0.0; LFOS],
            phases: [[0.0; MAX_UNISON]; OSCILLATORS],
            sub_phase: 0.0,
            noise: Noise::default(),
            noise_low: 0.0,
            noise_phase: 0.0,
            noise_held: 0.0,
            last: [0.0; OSCILLATORS],
            filters: Filters::default(),
            last_dests: [0.0; DESTS],
            fx_mods: [0.0; FX_DESTS],
        }
    }
}

/// One oscillator's settings for one control block.
struct OscBlock {
    table: usize,
    first: usize,
    mix: f32,
    level: usize,
    warp: f64,
    gain: f64,
    pitch: f64,
    /// Hard sync ratio, for the mip level.
    sync: f64,
    /// Unison ratios and gains rebuilt for modulated detune or pan.
    spread: Option<([f64; MAX_UNISON], [[f64; 2]; MAX_UNISON])>,
}

impl Voice {
    pub(super) fn active(&self) -> bool {
        self.amp.active()
    }

    pub(super) fn released(&self) -> bool {
        self.amp.released()
    }

    /// Starts `note`, gliding from key `from`. Clears memory without allocating.
    pub(super) fn start(
        &mut self,
        note: NoteEvent,
        from: f64,
        age: u64,
        patch: &Patch,
        lfo_cycles: &[f64; LFOS],
    ) {
        let seed = age.wrapping_mul(0x2545_f491) as i64;
        self.note = Some(note);
        self.expression = VoiceExpression::default();
        self.age = age;
        self.velocity = f64::from(note.velocity.clamp(0.0, 1.0));
        self.random = hash(seed);
        self.key = from;
        self.target = note.pitch();
        self.glide_distance = (self.target - self.key).abs();
        self.pitch_clock = 0.0;
        self.clock = 0.0;
        self.blocks = 0;
        for (offset, (lfo, cycles)) in self
            .lfo_offset
            .iter_mut()
            .zip(patch.lfos.iter().zip(lfo_cycles))
        {
            *offset = if lfo.restarts() { -cycles } else { 0.0 };
            if lfo.phase != 0.0 {
                *offset += lfo.phase;
            }
        }
        self.lfo_drift = [0.0; LFOS];
        self.lfo_smooth = [0.0; LFOS];
        for (osc_index, (phases, osc)) in self.phases.iter_mut().zip(&patch.osc).enumerate() {
            for (index, phase) in phases.iter_mut().enumerate() {
                let spread = hash(seed ^ ((osc_index * MAX_UNISON + index) as i64 + 1)) * 0.5 + 0.5;
                *phase = (osc.phase + spread * osc.random).fract();
            }
        }
        self.sub_phase = 0.0;
        self.noise = Noise::seeded(age as u32);
        self.noise_low = 0.0;
        self.noise_phase = 1.0;
        self.noise_held = 0.0;
        self.last = [0.0; OSCILLATORS];
        self.filters.clear();
        self.last_dests = [0.0; DESTS];
        self.amp = Envelope::default();
        self.amp.trigger();
        for env in &mut self.envs {
            *env = Envelope::default();
            env.trigger();
        }
        self.env_levels = [0.0; ENVELOPES - 1];
        self.amp_level = 0.0;
    }

    /// Moves a sounding mono voice to `key`, sliding when `glide`.
    pub(super) fn retarget(&mut self, note: NoteEvent, glide: bool, retrigger: bool) {
        self.note = Some(note);
        self.expression = VoiceExpression::default();
        self.target = note.pitch();
        if !glide {
            self.key = self.target;
        }
        self.glide_distance = (self.target - self.key).abs();
        if retrigger {
            self.pitch_clock = 0.0;
            self.amp.trigger();
            self.envs.iter_mut().for_each(Envelope::trigger);
        }
    }

    pub(super) fn release(&mut self) {
        self.amp.release();
        self.envs.iter_mut().for_each(Envelope::release);
    }

    pub(super) fn silence(&mut self) {
        self.note = None;
        self.amp = Envelope::default();
        self.envs = [Envelope::default(); ENVELOPES - 1];
        self.fx_mods = [0.0; FX_DESTS];
    }

    /// The value of LFO `index` for this voice, shaped by its mode, delay,
    /// rise and smoothing.
    fn lfo(&mut self, index: usize, patch: &Patch, shared: &Shared, len: usize) -> f64 {
        let lfo = &patch.lfos[index];
        if lfo.shaped() && self.clock < lfo.delay {
            // A restarting LFO starts its cycle when the delay ends.
            if lfo.restarts() {
                self.lfo_offset[index] = lfo.phase - shared.lfo_cycles[index];
                self.lfo_drift[index] = 0.0;
            }
            self.lfo_smooth[index] = 0.0;
            return 0.0;
        }
        let mut cycles = shared.lfo_cycles[index] + self.lfo_offset[index];
        if self.lfo_drift[index] != 0.0 {
            cycles += self.lfo_drift[index];
        }
        if lfo.mode == LFO_ENVELOPE {
            cycles = cycles.min(lfo.phase + ONE_SHOT_END);
        }
        let mut value = lfo_value(lfo.shape, cycles);
        if !lfo.shaped() {
            return value;
        }
        if lfo.rise > 0.0 {
            value *= ((self.clock - lfo.delay) / lfo.rise).min(1.0);
        }
        if lfo.smooth_ms > 0.0 {
            let coef = 1.0 - (-(len as f64) / (lfo.smooth_ms * 0.001 * patch.rate)).exp();
            self.lfo_smooth[index] += coef * (value - self.lfo_smooth[index]);
            value = self.lfo_smooth[index];
        }
        value
    }

    fn destinations(&mut self, patch: &Patch, shared: &Shared, len: usize) -> Destinations {
        let mut sources = [0.0; SOURCES];
        for (index, level) in self.env_levels.iter().enumerate() {
            sources[SOURCE_ENV + index] = *level;
        }
        for index in 0..LFOS {
            let slot = if index < SOURCE_VELOCITY - SOURCE_LFO {
                SOURCE_LFO + index
            } else {
                SOURCE_LFO_LATE + index - (SOURCE_VELOCITY - SOURCE_LFO)
            };
            sources[slot] = self.lfo(index, patch, shared, len);
        }
        sources[SOURCE_VELOCITY] = self.velocity;
        sources[SOURCE_KEY] = (self.key - TRACKING_KEY) / KEY_SOURCE_SPAN;
        sources[SOURCE_RANDOM] = self.random;
        sources[SOURCE_AMP_ENV] = self.amp_level;
        sources[SOURCE_MOD_WHEEL] = patch.mod_wheel;
        sources[SOURCE_AFTERTOUCH] = patch.aftertouch;
        sources[SOURCE_BEND] = shared.wheel;
        for (index, value) in patch.macros.iter().enumerate() {
            let moved = self.last_dests[DEST_MACRO + index];
            sources[SOURCE_MACRO + index] = if moved == 0.0 {
                *value
            } else {
                (value + moved).clamp(0.0, 1.0)
            };
        }
        sources[SOURCE_BLOCK_RANDOM] = hash(((self.age as i64) << 24) ^ self.blocks as i64);
        sources[SOURCE_CONSTANT] = 1.0;
        let mut dests = [0.0; DESTS];
        for row in &patch.mods {
            if row.source > 0 && row.source < SOURCES && row.dest > 0 && row.dest < DESTS {
                let mut value = sources[row.source];
                if row.bipolar {
                    value = 2.0 * value - 1.0;
                }
                if row.bend != 0.0 {
                    value = value.signum() * bend(value.abs().min(1.0), row.bend);
                }
                if row.aux > 0 && row.aux < SOURCES {
                    value *= sources[row.aux];
                }
                dests[row.dest] += value * row.amount;
            }
        }
        dests
    }

    /// The envelope shape of envelope `index`, with its times modulated.
    fn env_shape(patch: &Patch, dests: &Destinations, index: usize) -> Shape {
        let base = DEST_ENV + index * DEST_ENV_STRIDE;
        let moves = [dests[base], dests[base + 1], dests[base + 2]];
        if moves.iter().all(|amount| *amount == 0.0) {
            return patch.envs[index];
        }
        let [attack, decay, sustain, release] = patch.env_times[index];
        let scale = |ms: f64, amount: f64| ms * (amount * MOD_ENV_OCTAVES).exp2();
        Shape::new(
            [
                scale(attack, moves[0]),
                scale(decay, moves[1]),
                sustain,
                scale(release, moves[2]),
            ],
            patch.env_holds[index],
            patch.env_curves[index],
            patch.rate,
        )
    }

    fn osc_block(
        &self,
        index: usize,
        patch: &Patch,
        tables: &TableSet,
        dests: &Destinations,
    ) -> OscBlock {
        let osc: &OscPatch = &patch.osc[index];
        let base = DEST_OSC[index];
        let extra = DEST_OSC_EXTRA[index];
        let table = tables.get(index, osc.table);
        let (first, mix) = frame_position(table, osc.position + dests[base + DEST_POSITION]);
        let warp = (osc.warp + dests[base + DEST_WARP]).clamp(0.0, 1.0);
        let mut pitch = osc.semitones + dests[base + DEST_PITCH] * MOD_PITCH_SEMITONES;
        let fine = dests[extra + DEST_FINE];
        if fine != 0.0 {
            pitch += fine * MOD_FINE_CENTS / CENTS_PER_SEMITONE;
        }
        let sync = if osc.warp_mode == WARP_SYNC {
            1.0 + warp * (SYNC_MAX_RATIO - 1.0)
        } else {
            1.0
        };
        let (detune, pan) = (dests[extra + DEST_DETUNE], dests[extra + DEST_PAN_OFFSET]);
        let spread = (detune != 0.0 || pan != 0.0).then(|| {
            let mut ratios = osc.ratios;
            let mut gains = osc.gains;
            osc.spread_into(
                (osc.detune + detune).clamp(0.0, 1.0),
                osc.pan + pan,
                &mut ratios,
                &mut gains,
            );
            (ratios, gains)
        });
        OscBlock {
            table: osc.table,
            first,
            mix,
            level: 0,
            warp,
            gain: if osc.on {
                (osc.level + dests[base + DEST_LEVEL]).clamp(0.0, 1.0)
            } else {
                0.0
            },
            pitch,
            sync,
            spread,
        }
    }

    /// Adds one control block of this voice into `left` and `right`.
    pub(super) fn render(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        patch: &Patch,
        tables: &TableSet,
        shared: &Shared,
    ) {
        if !self.active() {
            return;
        }
        let rate = patch.rate;
        let len = left.len();
        let bend = shared.bend + self.expression.bend();
        let dests = self.destinations(patch, shared, len);
        // The pitch envelope moves the oscillators and sub once per control
        // block, read at the block's middle. Off, it adds nothing at all.
        let shift = if patch.pitch_env.sweeping(self.pitch_clock) {
            let middle = self.pitch_clock + len as f64 * 0.5;
            self.pitch_clock += len as f64;
            patch.pitch_env.semitones(middle)
        } else {
            0.0
        };
        // Mod envelopes run at the control rate.
        for (index, (env, level)) in self.envs.iter_mut().zip(&mut self.env_levels).enumerate() {
            let shape = Self::env_shape(patch, &dests, index + 1);
            for _ in 0..len {
                *level = env.next(&shape);
            }
        }
        let amp_shape = Self::env_shape(patch, &dests, 0);
        let filters: [FilterBlock; FILTERS] = std::array::from_fn(|index| {
            let base = DEST_FILTER[index];
            let extra = DEST_FILTER_EXTRA[index];
            FilterBlock::new(
                &patch.filters[index],
                self.key,
                &FilterMods {
                    cutoff: dests[base + DEST_CUTOFF],
                    resonance: dests[base + DEST_RESONANCE],
                    drive: dests[extra + DEST_DRIVE],
                    mix: dests[extra + DEST_MIX],
                    pan: dests[extra + DEST_FILTER_PAN],
                },
                rate,
            )
        });
        let mut osc: [OscBlock; OSCILLATORS] =
            std::array::from_fn(|index| self.osc_block(index, patch, tables, &dests));
        for block in &mut osc {
            let step = hz(self.key + shift + block.pitch + bend) / rate;
            block.level = mip_level(step * block.sync);
        }
        let sub_level = (patch.sub_level + dests[DEST_SUB]).clamp(0.0, 1.0);
        let noise_level = (patch.noise_level + dests[DEST_NOISE]).clamp(0.0, 1.0);
        let amp_mod = (1.0 + dests[DEST_AMP]).clamp(0.0, 2.0);
        let pan = dests[DEST_PAN].clamp(-1.0, 1.0);
        let balance = [(1.0 - pan).min(1.0), (1.0 + pan).min(1.0)];
        let place = |pan: f64| {
            let pan = pan.clamp(-1.0, 1.0);
            (pan != 0.0).then(|| [(1.0 - pan).min(1.0), (1.0 + pan).min(1.0)])
        };
        let sub_balance = place(patch.sub_pan + dests[DEST_SUB_PAN]);
        let noise_balance = place(patch.noise_pan + dests[DEST_NOISE_PAN]);
        let noise_step = if patch.noise_key == 0.0 {
            patch.noise_rate
        } else {
            patch.noise_rate
                * ((self.key - TRACKING_KEY) * patch.noise_key / SEMITONES_PER_OCTAVE).exp2()
        };
        let velocity = 1.0 + patch.velocity * (self.velocity - 1.0);
        let gain = velocity * patch.level * amp_mod;
        let route = |source: usize| {
            if patch.routed {
                patch.routes[source].min(ROUTES - 1)
            } else {
                ROUTE_BOTH
            }
        };
        let routes: [usize; ROUTE_SOURCES] = std::array::from_fn(route);
        let on: [bool; OSCILLATORS] = std::array::from_fn(|index| patch.osc[index].on);
        let steps = |key: f64| -> [f64; OSCILLATORS + 1] {
            let mut steps = [hz(key + bend) * patch.sub_ratio / rate; OSCILLATORS + 1];
            for ((step, block), on) in steps.iter_mut().zip(&osc).zip(on) {
                if on {
                    *step = hz(key + block.pitch + bend) / rate;
                }
            }
            steps
        };
        let mut step = steps(self.key + shift);
        for frame in 0..len {
            if !self.amp.active() {
                break;
            }
            if self.key != self.target {
                let glide = self.glide_distance * patch.glide_step;
                let distance = self.target - self.key;
                if patch.glide_curve == 0.0 {
                    self.key += distance.clamp(-glide, glide);
                } else {
                    let eased = distance * (1.0 - (-GLIDE_EXP_RATE * patch.glide_step).exp());
                    self.key += distance.clamp(-glide, glide) * (1.0 - patch.glide_curve)
                        + eased * patch.glide_curve;
                    if (self.target - self.key).abs() < GLIDE_SNAP {
                        self.key = self.target;
                    }
                }
                step = steps(self.key + shift);
            }
            let amp = self.amp.next(&amp_shape);
            let mut buses: [Buses; CHANNELS] = [[0.0; ROUTES]; CHANNELS];
            // C, then B, then A, so A can read B's sample of this frame for FM.
            for index in [2, 1, 0] {
                let block = &osc[index];
                let osc_patch = &patch.osc[index];
                // A silent oscillator still runs, so it can drive FM.
                if !osc_patch.on {
                    continue;
                }
                let table = tables.get(index, block.table);
                let step = step[index];
                let other = self.last[MOD_SOURCE_OSC[index]];
                let (ratios, gains) = match &block.spread {
                    Some((ratios, gains)) => (ratios, gains),
                    None => (&osc_patch.ratios, &osc_patch.gains),
                };
                let ring = match osc_patch.warp_mode {
                    WARP_AM => Some(1.0 - block.warp + block.warp * (0.5 + 0.5 * other)),
                    WARP_RM => Some(1.0 - block.warp + block.warp * other),
                    _ => None,
                };
                let bus = routes[index];
                let mut mono = 0.0;
                for unison in 0..osc_patch.unison {
                    let phase = &mut self.phases[index][unison];
                    let unison_step = (step * ratios[unison]).min(MAX_STEP);
                    let read = warp(*phase, osc_patch.warp_mode, block.warp, other);
                    *phase += unison_step;
                    *phase -= phase.floor();
                    let mut sample =
                        f64::from(table.read(block.first, block.mix, block.level, read));
                    if osc_patch.warp_mode == WARP_PWM {
                        let shifted = read + PWM_OFFSET.0 + block.warp * PWM_OFFSET.1;
                        let other =
                            table.read(block.first, block.mix, block.level, shifted.fract());
                        sample = (sample - f64::from(other)) * 0.5;
                    }
                    if let Some(ring) = ring {
                        sample *= ring;
                    }
                    let [l, r] = gains[unison];
                    buses[0][bus] += sample * l * block.gain;
                    buses[1][bus] += sample * r * block.gain;
                    mono += sample;
                }
                self.last[index] = mono / osc_patch.unison as f64;
            }
            if patch.sub_on && sub_level > 0.0 {
                let step = step[OSCILLATORS].min(MAX_STEP);
                let sample =
                    oscillator(patch.sub_shape, self.sub_phase, step, &mut self.noise) * sub_level;
                self.sub_phase = (self.sub_phase + step).fract();
                let bus = routes[ROUTE_SUB];
                match sub_balance {
                    None => {
                        buses[0][bus] += sample;
                        buses[1][bus] += sample;
                    }
                    Some([l, r]) => {
                        buses[0][bus] += sample * l;
                        buses[1][bus] += sample * r;
                    }
                }
            }
            if patch.noise_on && noise_level > 0.0 {
                let white = if noise_step < 1.0 {
                    self.noise_phase += noise_step;
                    if self.noise_phase >= 1.0 {
                        self.noise_phase -= self.noise_phase.floor();
                        self.noise_held = self.noise.next();
                    }
                    self.noise_held
                } else {
                    self.noise.next()
                };
                self.noise_low += patch.noise_coef * (white - self.noise_low);
                let sample = self.noise_low * noise_level;
                let bus = routes[ROUTE_NOISE];
                match noise_balance {
                    None => {
                        buses[0][bus] += sample;
                        buses[1][bus] += sample;
                    }
                    Some([l, r]) => {
                        buses[0][bus] += sample * l;
                        buses[1][bus] += sample * r;
                    }
                }
            }
            let level = amp * gain;
            for (channel, out) in [&mut left[frame], &mut right[frame]]
                .into_iter()
                .enumerate()
            {
                let filtered = if patch.routed {
                    self.filters
                        .run_routed(channel, &buses[channel], &filters, patch.parallel)
                } else {
                    self.filters.run(
                        channel,
                        buses[channel][ROUTE_BOTH],
                        &filters,
                        patch.parallel,
                    )
                };
                *out += (filtered * level * balance[channel]) as f32;
            }
        }
        self.amp_level = self.amp.output();
        self.clock += len as f64;
        self.blocks = self.blocks.wrapping_add(1);
        for (index, rate) in shared.lfo_rates.iter().enumerate() {
            let amount = dests[DEST_LFO_RATE + index];
            if amount != 0.0 {
                self.lfo_drift[index] +=
                    len as f64 * rate * ((amount * MOD_RATE_OCTAVES).exp2() - 1.0);
            }
        }
        self.fx_mods
            .copy_from_slice(&dests[DEST_FX..DEST_FX + FX_DESTS]);
        self.last_dests = dests;
        if !self.amp.active() {
            self.note = None;
            self.fx_mods = [0.0; FX_DESTS];
        }
    }
}

/// The read phase of a warped oscillator.
#[inline]
fn warp(phase: f64, mode: usize, amount: f64, other: f64) -> f64 {
    match mode {
        WARP_SYNC => {
            let read = phase * (1.0 + amount * (SYNC_MAX_RATIO - 1.0));
            read - read.floor()
        }
        WARP_BEND => {
            let g = 1.0 + amount * BEND_MAX;
            phase / (g - (g - 1.0) * phase)
        }
        WARP_BEND_DOWN => {
            let g = 1.0 + amount * BEND_MAX;
            g * phase / (1.0 + (g - 1.0) * phase)
        }
        WARP_PULSE => {
            let width = 1.0 - amount * (1.0 - PULSE_MIN_WIDTH);
            if phase < width { phase / width } else { 0.0 }
        }
        WARP_MIRROR => {
            let turn = 1.0 - 0.5 * amount;
            if phase < turn {
                phase / turn
            } else {
                (1.0 - phase) / (1.0 - turn)
            }
        }
        WARP_FM => {
            let read = phase + amount * FM_INDEX * other;
            read - read.floor()
        }
        WARP_ASYM => {
            let middle = 0.5 + amount * ASYM_MAX;
            if phase < middle {
                0.5 * phase / middle
            } else {
                0.5 + 0.5 * (phase - middle) / (1.0 - middle)
            }
        }
        WARP_QUANTIZE => {
            let bits = QUANTIZE_BITS.0 + (QUANTIZE_BITS.1 - QUANTIZE_BITS.0) * amount;
            let steps = bits.exp2().round();
            (phase * steps).floor() / steps
        }
        _ => phase,
    }
}
