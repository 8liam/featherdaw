//! One Prism voice: two wavetable oscillators with unison, sub, noise, two
//! filters, envelopes and per-voice modulation.

use std::f64::consts::PI;

use super::config::*;
use super::patch::{FilterPatch, Patch, hash, lfo_value};
use super::tables::{TableSet, frame_position, mip_level};
use crate::NoteEvent;
use crate::builtin::instrument::{Envelope, Noise, hz, oscillator};
use crate::config::CHANNELS;

/// A state-variable filter (topology-preserving form) for one channel.
#[derive(Clone, Copy, Default)]
struct Svf {
    band: f64,
    low: f64,
}

#[derive(Clone, Copy, Default)]
struct SvfCoefficients {
    a1: f64,
    a2: f64,
    a3: f64,
    damping: f64,
}

impl SvfCoefficients {
    fn new(cutoff: f64, resonance: f64, rate: f64) -> Self {
        let g = (PI * cutoff / rate).tan();
        let damping = DAMPING_OPEN + (DAMPING_RESONANT - DAMPING_OPEN) * resonance.clamp(0.0, 1.0);
        let a1 = 1.0 / (1.0 + g * (g + damping));
        let a2 = g * a1;
        Self {
            a1,
            a2,
            a3: g * a2,
            damping,
        }
    }
}

impl Svf {
    fn next(&mut self, input: f64, c: &SvfCoefficients, kind: usize) -> f64 {
        let v3 = input - self.low;
        let v1 = c.a1 * self.band + c.a2 * v3;
        let v2 = self.low + c.a2 * self.band + c.a3 * v3;
        self.band = 2.0 * v1 - self.band;
        self.low = 2.0 * v2 - self.low;
        let high = input - c.damping * v1 - v2;
        match kind {
            FILTER_LOW => v2,
            FILTER_HIGH => high,
            FILTER_BAND => v1,
            FILTER_NOTCH => v2 + high,
            _ => input,
        }
    }
}

/// A feedback comb tuned to the cutoff. The buffer is allocated once, when
/// the voice is built.
struct Comb {
    buffer: Box<[f32]>,
    write: usize,
}

impl Default for Comb {
    fn default() -> Self {
        Self {
            buffer: vec![0.0; COMB_LEN].into_boxed_slice(),
            write: 0,
        }
    }
}

impl Comb {
    fn clear(&mut self) {
        self.buffer.fill(0.0);
        self.write = 0;
    }

    fn next(&mut self, input: f64, delay: f64, feedback: f64) -> f64 {
        let whole = delay as usize;
        let fraction = delay - whole as f64;
        let read =
            |offset: usize| f64::from(self.buffer[(self.write + COMB_LEN - offset) % COMB_LEN]);
        let delayed = read(whole) + (read(whole + 1) - read(whole)) * fraction;
        let output = input + feedback * delayed;
        self.buffer[self.write] = output as f32;
        self.write = (self.write + 1) % COMB_LEN;
        output * (1.0 - feedback * 0.5)
    }
}

/// Coefficients of one filter for one control block.
#[derive(Clone, Copy, Default)]
struct FilterBlock {
    on: bool,
    kind: usize,
    svf: SvfCoefficients,
    comb_delay: f64,
    comb_feedback: f64,
    drive: f64,
}

impl FilterBlock {
    fn new(patch: &FilterPatch, key: f64, cutoff_mod: f64, resonance_mod: f64, rate: f64) -> Self {
        let semitones = (key - TRACKING_KEY) * patch.key + cutoff_mod * MOD_CUTOFF_SEMITONES;
        let cutoff = (patch.cutoff * (semitones / SEMITONES_PER_OCTAVE).exp2())
            .clamp(MIN_CUTOFF_HZ, rate * MAX_CUTOFF_RATIO);
        let resonance = (patch.resonance + resonance_mod).clamp(0.0, 1.0);
        Self {
            on: patch.on,
            kind: patch.kind,
            svf: SvfCoefficients::new(cutoff, resonance, rate),
            comb_delay: (rate / cutoff).clamp(2.0, (COMB_LEN - 2) as f64),
            comb_feedback: resonance * COMB_MAX_FEEDBACK,
            drive: 1.0 + patch.drive * DRIVE_MAX_GAIN,
        }
    }
}

/// Per-voice filter memory: one state per filter and channel.
#[derive(Default)]
struct Filters {
    svf: [[Svf; CHANNELS]; FILTERS],
    comb: [[Comb; CHANNELS]; FILTERS],
}

impl Filters {
    fn clear(&mut self) {
        self.svf = Default::default();
        self.comb.iter_mut().flatten().for_each(Comb::clear);
    }

    fn one(&mut self, index: usize, channel: usize, input: f64, block: &FilterBlock) -> f64 {
        // Gain into a soft knee: unity while the drive is off.
        let input = input * block.drive / (1.0 + input.abs() * (block.drive - 1.0));
        if block.kind == FILTER_TYPE_LABELS.len() - 1 {
            self.comb[index][channel].next(input, block.comb_delay, block.comb_feedback)
        } else {
            self.svf[index][channel].next(input, &block.svf, block.kind)
        }
    }

    fn run(
        &mut self,
        channel: usize,
        input: f64,
        blocks: &[FilterBlock; FILTERS],
        parallel: bool,
    ) -> f64 {
        if parallel {
            let mut sum = 0.0;
            let mut any = false;
            for (index, block) in blocks.iter().enumerate() {
                if block.on {
                    sum += self.one(index, channel, input, block);
                    any = true;
                }
            }
            if any { sum } else { input }
        } else {
            let mut signal = input;
            for (index, block) in blocks.iter().enumerate() {
                if block.on {
                    signal = self.one(index, channel, signal, block);
                }
            }
            signal
        }
    }
}

/// Modulation of one control block, summed from the matrix.
type Destinations = [f64; DESTS];

pub(super) struct Voice {
    pub(super) note: Option<NoteEvent>,
    pub(super) age: u64,
    pub(super) amp: Envelope,
    envs: [Envelope; ENVELOPES - 1],
    /// Level of each mod envelope at the end of the last control block.
    env_levels: [f64; ENVELOPES - 1],
    velocity: f64,
    random: f64,
    key: f64,
    target: f64,
    glide_distance: f64,
    /// Frames since the pitch envelope last started.
    pitch_clock: f64,
    lfo_offset: [f64; LFOS],
    phases: [[f64; MAX_UNISON]; OSCILLATORS],
    sub_phase: f64,
    noise: Noise,
    noise_low: f64,
    /// Last mono output of each oscillator, for FM warp.
    last: [f64; OSCILLATORS],
    filters: Filters,
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            note: None,
            age: 0,
            amp: Envelope::default(),
            envs: [Envelope::default(); ENVELOPES - 1],
            env_levels: [0.0; ENVELOPES - 1],
            velocity: 0.0,
            random: 0.0,
            key: 0.0,
            target: 0.0,
            glide_distance: 0.0,
            pitch_clock: 0.0,
            lfo_offset: [0.0; LFOS],
            phases: [[0.0; MAX_UNISON]; OSCILLATORS],
            sub_phase: 0.0,
            noise: Noise::default(),
            noise_low: 0.0,
            last: [0.0; OSCILLATORS],
            filters: Filters::default(),
        }
    }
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
        self.age = age;
        self.velocity = f64::from(note.velocity.clamp(0.0, 1.0));
        self.random = hash(seed);
        self.key = from;
        self.target = f64::from(note.key);
        self.glide_distance = (self.target - self.key).abs();
        self.pitch_clock = 0.0;
        for (offset, (lfo, cycles)) in self
            .lfo_offset
            .iter_mut()
            .zip(patch.lfos.iter().zip(lfo_cycles))
        {
            *offset = if lfo.retrigger { -cycles } else { 0.0 };
        }
        for (osc_index, (phases, osc)) in self.phases.iter_mut().zip(&patch.osc).enumerate() {
            for (index, phase) in phases.iter_mut().enumerate() {
                let spread = hash(seed ^ ((osc_index * MAX_UNISON + index) as i64 + 1)) * 0.5 + 0.5;
                *phase = (osc.phase + spread * osc.random).fract();
            }
        }
        self.sub_phase = 0.0;
        self.noise = Noise::seeded(age as u32);
        self.noise_low = 0.0;
        self.last = [0.0; OSCILLATORS];
        self.filters.clear();
        self.amp = Envelope::default();
        self.amp.trigger();
        for env in &mut self.envs {
            *env = Envelope::default();
            env.trigger();
        }
        self.env_levels = [0.0; ENVELOPES - 1];
    }

    /// Moves a sounding mono voice to `key`, sliding when `glide`.
    pub(super) fn retarget(&mut self, note: NoteEvent, glide: bool, retrigger: bool) {
        self.note = Some(note);
        self.target = f64::from(note.key);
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
    }

    fn destinations(&self, patch: &Patch, lfo_cycles: &[f64; LFOS]) -> Destinations {
        let mut sources = [0.0; SOURCES];
        for (index, level) in self.env_levels.iter().enumerate() {
            sources[SOURCE_ENV + index] = *level;
        }
        for (index, lfo) in patch.lfos.iter().enumerate() {
            sources[SOURCE_LFO + index] =
                lfo_value(lfo.shape, lfo_cycles[index] + self.lfo_offset[index]);
        }
        sources[SOURCE_VELOCITY] = self.velocity;
        sources[SOURCE_KEY] = (self.key - TRACKING_KEY) / KEY_SOURCE_SPAN;
        sources[SOURCE_RANDOM] = self.random;
        let mut dests = [0.0; DESTS];
        for row in &patch.mods {
            if row.source > 0 && row.source < SOURCES && row.dest > 0 && row.dest < DESTS {
                dests[row.dest] += sources[row.source] * row.amount;
            }
        }
        dests
    }

    /// Adds one control block of this voice into `left` and `right`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn render(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        patch: &Patch,
        tables: &TableSet,
        lfo_cycles: &[f64; LFOS],
        bend: f64,
    ) {
        if !self.active() {
            return;
        }
        let rate = patch.rate;
        let len = left.len();
        let dests = self.destinations(patch, lfo_cycles);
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
        for ((env, level), adsr) in self
            .envs
            .iter_mut()
            .zip(&mut self.env_levels)
            .zip(&patch.envs[1..])
        {
            for _ in 0..len {
                *level = env.next(*adsr);
            }
        }
        let filters: [FilterBlock; FILTERS] = std::array::from_fn(|index| {
            let base = DEST_FILTER[index];
            FilterBlock::new(
                &patch.filters[index],
                self.key,
                dests[base + DEST_CUTOFF],
                dests[base + DEST_RESONANCE],
                rate,
            )
        });
        struct OscBlock {
            table: usize,
            first: usize,
            mix: f32,
            level: usize,
            warp: f64,
            gain: f64,
            pitch: f64,
        }
        let osc: [OscBlock; OSCILLATORS] = std::array::from_fn(|index| {
            let osc = &patch.osc[index];
            let base = DEST_OSC[index];
            let table = tables.get(index, osc.table);
            let (first, mix) = frame_position(table, osc.position + dests[base + DEST_POSITION]);
            let warp = (osc.warp + dests[base + DEST_WARP]).clamp(0.0, 1.0);
            let pitch = osc.semitones + dests[base + DEST_PITCH] * MOD_PITCH_SEMITONES;
            let sync = if osc.warp_mode == WARP_SYNC {
                1.0 + warp * (SYNC_MAX_RATIO - 1.0)
            } else {
                1.0
            };
            let step = hz(self.key + shift + pitch + bend) / rate;
            OscBlock {
                table: osc.table,
                first,
                mix,
                level: mip_level(step * sync),
                warp,
                gain: if osc.on {
                    (osc.level + dests[base + DEST_LEVEL]).clamp(0.0, 1.0)
                } else {
                    0.0
                },
                pitch,
            }
        });
        let sub_level = (patch.sub_level + dests[DEST_SUB]).clamp(0.0, 1.0);
        let noise_level = (patch.noise_level + dests[DEST_NOISE]).clamp(0.0, 1.0);
        let amp_mod = (1.0 + dests[DEST_AMP]).clamp(0.0, 2.0);
        let pan = dests[DEST_PAN].clamp(-1.0, 1.0);
        let balance = [(1.0 - pan).min(1.0), (1.0 + pan).min(1.0)];
        let velocity = 1.0 + patch.velocity * (self.velocity - 1.0);
        let gain = velocity * patch.level * amp_mod;
        let steps = |key: f64| -> [f64; OSCILLATORS + 1] {
            let mut steps = [hz(key + bend) * patch.sub_ratio / rate; OSCILLATORS + 1];
            for (step, block) in steps.iter_mut().zip(&osc) {
                *step = hz(key + block.pitch + bend) / rate;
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
                self.key += (self.target - self.key).clamp(-glide, glide);
                step = steps(self.key + shift);
            }
            let amp = self.amp.next(patch.envs[0]);
            let mut mix = [0.0; CHANNELS];
            // B first, so A can read B's sample of this frame for FM.
            for index in [1, 0] {
                let block = &osc[index];
                let osc_patch = &patch.osc[index];
                // A silent oscillator still runs, so it can drive FM.
                if !osc_patch.on {
                    continue;
                }
                let table = tables.get(index, block.table);
                let step = step[index];
                let other = self.last[1 - index];
                let mut mono = 0.0;
                for unison in 0..osc_patch.unison {
                    let phase = &mut self.phases[index][unison];
                    let unison_step = (step * osc_patch.ratios[unison]).min(MAX_STEP);
                    let read = warp(*phase, osc_patch.warp_mode, block.warp, other);
                    *phase += unison_step;
                    *phase -= phase.floor();
                    let sample = f64::from(table.read(block.first, block.mix, block.level, read));
                    let [l, r] = osc_patch.gains[unison];
                    mix[0] += sample * l * block.gain;
                    mix[1] += sample * r * block.gain;
                    mono += sample;
                }
                self.last[index] = mono / osc_patch.unison as f64;
            }
            if patch.sub_on && sub_level > 0.0 {
                let step = step[OSCILLATORS].min(MAX_STEP);
                let sample =
                    oscillator(patch.sub_shape, self.sub_phase, step, &mut self.noise) * sub_level;
                self.sub_phase = (self.sub_phase + step).fract();
                mix[0] += sample;
                mix[1] += sample;
            }
            if patch.noise_on && noise_level > 0.0 {
                self.noise_low += patch.noise_coef * (self.noise.next() - self.noise_low);
                let sample = self.noise_low * noise_level;
                mix[0] += sample;
                mix[1] += sample;
            }
            let level = amp * gain;
            for (channel, out) in [&mut left[frame], &mut right[frame]]
                .into_iter()
                .enumerate()
            {
                let filtered = self
                    .filters
                    .run(channel, mix[channel], &filters, patch.parallel);
                *out += (filtered * level * balance[channel]) as f32;
            }
        }
        if !self.amp.active() {
            self.note = None;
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
        _ => phase,
    }
}
