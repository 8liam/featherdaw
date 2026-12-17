//! One Stack voice and the per-block patch it reads.

use std::f64::consts::TAU;

use super::super::instrument::{Noise, hz, oscillator, ratio};
use super::config::*;
use super::env::{CurveEnv, EnvShape};
use super::filter::{Coeffs, FilterMemory, Kind};
use super::params::*;
use crate::NoteEvent;
use crate::config::CHANNELS;

/// How the first oscillator of a pair shapes the second.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PairMode {
    Off,
    Ring,
    Sync,
    Fm,
}

impl PairMode {
    fn from_choice(choice: f64) -> Self {
        match choice as usize {
            1 => Self::Ring,
            2 => Self::Sync,
            3 => Self::Fm,
            _ => Self::Off,
        }
    }
}

#[derive(Clone, Copy)]
struct OscPatch {
    /// Heard in the mix.
    on: bool,
    /// Rendered, because it is heard or modulates its partner.
    used: bool,
    wave: usize,
    count: usize,
    transpose: f64,
    level: f64,
    detune: f64,
    /// Detune in semitones either side at full detune amount.
    range: f64,
    /// Detune position of each saw, -1 to 1.
    offsets: [f64; MAX_HYPER],
    /// Left and right gain of each saw before the level.
    gains: [[f64; CHANNELS]; MAX_HYPER],
}

#[derive(Clone, Copy)]
struct FilterPatch {
    kind: Kind,
    cutoff: f64,
    resonance: f64,
    drive: f64,
    key_track: f64,
    env_amount: f64,
}

#[derive(Clone, Copy)]
struct Slot {
    source: usize,
    destination: usize,
    amount: f64,
}

/// LFO phases for the frames being rendered.
#[derive(Clone, Copy, Default)]
pub(super) struct LfoFrame {
    pub wave: [usize; LFOS],
    /// Unwrapped phase in cycles at the first frame.
    pub phase: [f64; LFOS],
    /// Cycles per frame.
    pub step: [f64; LFOS],
}

impl LfoFrame {
    fn value(&self, lfo: usize, frame: usize) -> f64 {
        let phase = self.phase[lfo] + self.step[lfo] * frame as f64;
        let cycle = phase.floor();
        let at = phase - cycle;
        match self.wave[lfo] {
            0 => (at * TAU).sin(),
            1 => 1.0 - 4.0 * (at - 0.5).abs(),
            2 => 2.0 * at - 1.0,
            3 => 1.0 - 2.0 * at,
            4 => {
                if at < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            _ => {
                let hash = (cycle as i64 as u64).wrapping_mul(RANDOM_LFO_HASH);
                (hash >> 11) as f64 / (1_u64 << 53) as f64 * 2.0 - 1.0
            }
        }
    }
}

/// Everything a voice reads from the parameters, built once per block.
pub(super) struct Patch {
    osc: [OscPatch; OSCILLATORS],
    pairs: [(PairMode, f64); OSCILLATORS / 2],
    filters: [FilterPatch; FILTERS],
    parallel: bool,
    pub envs: [EnvShape; ENVELOPES],
    slots: [Slot; MOD_SLOTS],
    slot_count: usize,
    glide_step: f64,
    pub velocity: f64,
    pub gain: f64,
    rate: f64,
    /// Pitch bend in semitones.
    pub bend: f64,
    pub lfo: LfoFrame,
    /// Pitch wander at full drift, in semitones. Zero turns drift off.
    drift: f64,
    /// Share of the way to its target the drift moves per frame.
    drift_slew: f64,
    /// Frames between drift targets.
    drift_period: f64,
}

impl Patch {
    pub(super) fn new(params: &[f64; COUNT], rate: f64) -> Self {
        let pairs: [(PairMode, f64); OSCILLATORS / 2] = std::array::from_fn(|pair| {
            (
                PairMode::from_choice(params[PAIR + 2 * pair]),
                params[PAIR + 2 * pair + 1],
            )
        });
        let wide = params[HYPER_CURVE] as usize == HYPER_CURVE_WIDE;
        let osc = std::array::from_fn(|index| {
            let p = |field: usize| params[OSC + index * OSC_LEN + field];
            let on = p(OSC_ON) >= 0.5;
            let modulates = index % 2 == 0 && pairs[index / 2].0 != PairMode::Off;
            let carrier_on = index % 2 == 0 && p(OSC_LEN + OSC_ON) >= 0.5;
            let wave = p(OSC_WAVE) as usize;
            let hyper = wave == WAVE_HYPER;
            let count = if hyper {
                (p(OSC_HYPER_VOICES) as usize).clamp(1, MAX_HYPER)
            } else {
                1
            };
            let (offsets, gains) = spread(
                count,
                if hyper { p(OSC_HYPER_DENSITY) } else { 0.0 },
                if hyper { p(OSC_HYPER_SPREAD) } else { 0.0 },
                p(OSC_PAN),
                wide,
            );
            OscPatch {
                on,
                used: on || (modulates && carrier_on),
                wave: if hyper { WAVE_SAW } else { wave },
                count,
                transpose: p(OSC_OCTAVE) * OCTAVE + p(OSC_SEMITONE) + p(OSC_FINE) / CENTS,
                level: p(OSC_LEVEL),
                detune: if hyper { p(OSC_HYPER_DETUNE) } else { 0.0 },
                range: if wide {
                    HYPER_WIDE_SEMITONES
                } else {
                    HYPER_DETUNE_SEMITONES
                },
                offsets,
                gains,
            }
        });
        let filters = std::array::from_fn(|index| {
            let p = |field: usize| params[FILTER + index * FILTER_LEN + field];
            FilterPatch {
                kind: Kind::from_choice(p(FILTER_TYPE)),
                cutoff: p(FILTER_CUTOFF),
                resonance: p(FILTER_RESONANCE),
                drive: p(FILTER_DRIVE),
                key_track: p(FILTER_KEY_TRACK),
                env_amount: p(FILTER_ENV_AMOUNT),
            }
        });
        let envs = std::array::from_fn(|index| {
            let base = ENV + index * ENV_LEN;
            EnvShape::new(std::array::from_fn(|i| params[base + i]), rate)
        });
        let mut slots = [Slot {
            source: 0,
            destination: 0,
            amount: 0.0,
        }; MOD_SLOTS];
        let mut slot_count = 0;
        for index in 0..MOD_SLOTS {
            let base = MOD + index * MOD_LEN;
            let slot = Slot {
                source: params[base + MOD_SOURCE] as usize,
                destination: params[base + MOD_DESTINATION] as usize,
                amount: params[base + MOD_AMOUNT],
            };
            if slot.source > 0
                && slot.source < SOURCE_COUNT
                && slot.destination > 0
                && slot.destination < DEST_COUNT
                && slot.amount != 0.0
            {
                slots[slot_count] = slot;
                slot_count += 1;
            }
        }
        Self {
            osc,
            pairs,
            filters,
            parallel: params[ROUTING] >= 0.5,
            envs,
            slots,
            slot_count,
            glide_step: 1.0 / (params[GLIDE] * 0.001 * rate).max(1.0),
            velocity: params[VELOCITY],
            gain: params[LEVEL],
            rate,
            bend: 0.0,
            lfo: LfoFrame::default(),
            drift: params[UNISON_DRIFT] * DRIFT_CENTS / CENTS,
            drift_slew: 1.0 / (DRIFT_PERIOD_SECONDS * rate),
            drift_period: DRIFT_PERIOD_SECONDS * rate,
        }
    }
}

/// Detune positions and stereo gains of `count` saws. The wide curve spaces
/// the saws unevenly, tight near the centre.
fn spread(
    count: usize,
    density: f64,
    width: f64,
    pan: f64,
    wide: bool,
) -> ([f64; MAX_HYPER], [[f64; CHANNELS]; MAX_HYPER]) {
    let mut offsets = [0.0; MAX_HYPER];
    let mut amps = [0.0; MAX_HYPER];
    let half = (count / 2).max(1) as f64;
    for (index, (offset, amp)) in offsets.iter_mut().zip(&mut amps).take(count).enumerate() {
        if index == 0 {
            *amp = if count > 1 {
                1.0 - HYPER_CENTRE_DUCK * density
            } else {
                1.0
            };
        } else {
            let rank = index.div_ceil(2) as f64;
            let sign = if index % 2 == 1 { -1.0 } else { 1.0 };
            *offset = if wide {
                sign * (rank / half).powf(HYPER_WIDE_SPACING)
            } else {
                sign * rank / half
            };
            *amp = density;
        }
    }
    let norm = 1.0
        / amps
            .iter()
            .map(|amp| amp * amp)
            .sum::<f64>()
            .sqrt()
            .max(1e-9);
    let gains = std::array::from_fn(|index| {
        let position = (pan + width * offsets[index]).clamp(-1.0, 1.0);
        let amp = amps[index] * norm;
        [amp * (1.0 - position).sqrt(), amp * (1.0 + position).sqrt()]
    });
    (offsets, gains)
}

/// Where one unison copy of a note sits.
#[derive(Clone, Copy)]
pub(super) struct Unison {
    /// Detune in semitones.
    pub detune: f64,
    pub pan: f64,
    /// Level against the other copies, from the unison mix.
    pub gain: f64,
}

/// A small random stream for drift and random phase, apart from the voice's
/// noise so turning them on leaves every other random value alone.
#[derive(Clone, Copy, Default)]
struct Wander(u32);

impl Wander {
    fn seeded(seed: u32) -> Self {
        Self((seed ^ DRIFT_SEED_SALT) | 1)
    }

    /// The next value, 0.0 up to 1.0.
    fn unit(&mut self) -> f64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        f64::from(x) / f64::from(u32::MAX)
    }

    fn bipolar(&mut self) -> f64 {
        self.unit() * 2.0 - 1.0
    }
}

#[derive(Default)]
pub(super) struct Voice {
    phases: [[f64; MAX_HYPER]; OSCILLATORS],
    noise: Noise,
    pub envs: [CurveEnv; ENVELOPES],
    memory: [[FilterMemory; CHANNELS]; FILTERS],
    key: f64,
    target: f64,
    glide_distance: f64,
    velocity: f64,
    random: f64,
    detune: f64,
    pan: f64,
    /// Unison mix gain of this copy.
    mix: f64,
    wander: Wander,
    /// Drift position, -1 to 1, its target, and frames since the target moved.
    drift: f64,
    drift_target: f64,
    drift_clock: f64,
    released: bool,
}

impl Voice {
    /// Starts a note at `from` (the previous key when gliding), placed as
    /// unison copy `unison`. `random_phase` also scatters the first saw of
    /// each oscillator, which otherwise starts at zero.
    pub(super) fn start(
        &mut self,
        note: NoteEvent,
        from: f64,
        unison: Unison,
        seed: u32,
        random_phase: bool,
    ) {
        let mut noise = Noise::seeded(seed);
        let mut wander = Wander::seeded(seed);
        let mut phases = [[0.0; MAX_HYPER]; OSCILLATORS];
        for osc in &mut phases {
            for phase in osc.iter_mut().skip(1) {
                *phase = noise.next() * 0.5 + 0.5;
            }
            if random_phase {
                osc[0] = wander.unit();
            }
        }
        let drift = wander.bipolar();
        let drift_target = wander.bipolar();
        *self = Self {
            phases,
            random: noise.next(),
            noise,
            key: from,
            target: f64::from(note.key),
            velocity: f64::from(note.velocity.clamp(0.0, 1.0)),
            detune: unison.detune,
            pan: unison.pan,
            mix: unison.gain,
            wander,
            drift,
            drift_target,
            ..Self::default()
        };
        self.glide_distance = (self.target - self.key).abs();
        for env in &mut self.envs {
            env.trigger();
        }
    }

    /// Moves a sounding mono voice to a new key, gliding if asked.
    pub(super) fn retarget(&mut self, note: NoteEvent, glide: bool, retrigger: bool) {
        self.target = f64::from(note.key);
        if !glide {
            self.key = self.target;
        }
        self.glide_distance = (self.target - self.key).abs();
        if retrigger {
            self.velocity = f64::from(note.velocity.clamp(0.0, 1.0));
            self.released = false;
            for env in &mut self.envs {
                env.trigger();
            }
        }
    }

    pub(super) fn release(&mut self) {
        if !self.released {
            self.released = true;
            for env in &mut self.envs {
                env.release();
            }
        }
    }

    pub(super) fn active(&self) -> bool {
        self.envs[0].active()
    }

    /// Adds this voice into `left` and `right`. Returns whether it still sounds.
    pub(super) fn render(&mut self, patch: &Patch, left: &mut [f32], right: &mut [f32]) -> bool {
        let frames = left.len();
        let velocity = 1.0 + patch.velocity * (self.velocity - 1.0);
        let mut done = 0;
        while done < frames {
            let count = CONTROL_FRAMES.min(frames - done);
            if self.key != self.target {
                let step = self.glide_distance * patch.glide_step * count as f64;
                self.key += (self.target - self.key).clamp(-step, step);
            }
            if patch.drift > 0.0 {
                self.wander_drift(patch, count as f64);
            }
            let mut sources = [0.0; SOURCE_COUNT];
            sources[SOURCE_ENV] = self.envs[0].level();
            for env in 1..ENVELOPES {
                sources[SOURCE_ENV + env] = self.envs[env].advance(&patch.envs[env], count as f64);
            }
            for lfo in 0..LFOS {
                sources[SOURCE_LFO + lfo] = patch.lfo.value(lfo, done);
            }
            sources[SOURCE_VELOCITY] = self.velocity;
            sources[SOURCE_KEY] = (self.key - KEY_CENTER) / KEY_SPAN;
            sources[SOURCE_RANDOM] = self.random;
            let mut mods = [0.0; DEST_COUNT];
            for slot in &patch.slots[..patch.slot_count] {
                mods[slot.destination] += sources[slot.source] * slot.amount;
            }
            let tick = Tick::new(self, patch, &mods, sources[SOURCE_ENV + 1]);
            let gain = velocity * patch.gain * (1.0 + mods[DEST_AMP]).clamp(0.0, 2.0) * self.mix;
            for frame in done..done + count {
                let amp = self.envs[0].advance(&patch.envs[0], 1.0);
                let [l, r] = self.frame(patch, &tick);
                let level = amp * gain;
                left[frame] += (l * level * tick.pan[0]) as f32;
                right[frame] += (r * level * tick.pan[1]) as f32;
                if !self.envs[0].active() {
                    return false;
                }
            }
            done += count;
        }
        true
    }

    /// Slides the drift toward its target over `frames`, picking a new
    /// target once a period has passed.
    fn wander_drift(&mut self, patch: &Patch, frames: f64) {
        self.drift_clock += frames;
        if self.drift_clock >= patch.drift_period {
            self.drift_clock -= patch.drift_period;
            self.drift_target = self.wander.bipolar();
        }
        let share = (patch.drift_slew * frames).min(1.0);
        self.drift += (self.drift_target - self.drift) * share;
    }

    fn frame(&mut self, patch: &Patch, tick: &Tick) -> [f64; CHANNELS] {
        let mut mix = [0.0; CHANNELS];
        let mut modulator = 0.0;
        let mut wrapped = false;
        for (index, osc) in patch.osc.iter().enumerate() {
            if !osc.used {
                continue;
            }
            let carrier = index % 2 == 1;
            let (mode, amount) = if carrier {
                (patch.pairs[index / 2].0, tick.pair_amount[index / 2])
            } else {
                (PairMode::Off, 0.0)
            };
            let phases = &mut self.phases[index][..osc.count];
            if mode == PairMode::Sync && wrapped {
                phases.fill(0.0);
            }
            let shift = if mode == PairMode::Fm {
                amount * FM_DEPTH * modulator
            } else {
                0.0
            };
            let ring = if mode == PairMode::Ring {
                1.0 - amount + amount * modulator
            } else {
                1.0
            };
            let mut first = 0.0;
            let mut first_wrapped = false;
            for (saw, phase) in phases.iter_mut().enumerate() {
                let step = tick.steps[index][saw];
                let read = if shift == 0.0 {
                    *phase
                } else {
                    (*phase + shift).rem_euclid(1.0)
                };
                let sample = oscillator(osc.wave, read, step, &mut self.noise);
                *phase += step;
                if *phase >= 1.0 {
                    *phase -= 1.0;
                    first_wrapped |= saw == 0;
                }
                if saw == 0 {
                    first = sample;
                }
                if osc.on {
                    let sample = sample * ring * tick.level[index];
                    mix[0] += sample * osc.gains[saw][0];
                    mix[1] += sample * osc.gains[saw][1];
                }
            }
            if !carrier {
                modulator = first;
                wrapped = first_wrapped;
            }
        }
        let [first, second] = &patch.filters;
        let one = first.kind != Kind::Off;
        let two = second.kind != Kind::Off;
        std::array::from_fn(|channel| {
            let [memory_one, memory_two] = &mut self.memory;
            let input = mix[channel];
            if patch.parallel && one && two {
                memory_one[channel].process(input, &tick.filters[0])
                    + memory_two[channel].process(input, &tick.filters[1])
            } else {
                let after = memory_one[channel].process(input, &tick.filters[0]);
                memory_two[channel].process(after, &tick.filters[1])
            }
        })
    }
}

/// Values that hold for one control period.
struct Tick {
    steps: [[f64; MAX_HYPER]; OSCILLATORS],
    level: [f64; OSCILLATORS],
    pair_amount: [f64; OSCILLATORS / 2],
    filters: [Coeffs; FILTERS],
    pan: [f64; CHANNELS],
}

impl Tick {
    fn new(voice: &Voice, patch: &Patch, mods: &[f64; DEST_COUNT], filter_env: f64) -> Self {
        let pair_amount = std::array::from_fn(|pair| {
            (patch.pairs[pair].1 + mods[DEST_PAIR_AMOUNT + pair]).clamp(0.0, 1.0)
        });
        let mut base =
            voice.key + patch.bend + voice.detune + mods[DEST_PITCH] * MOD_PITCH_SEMITONES;
        if patch.drift > 0.0 {
            base += voice.drift * patch.drift;
        }
        let mut steps = [[0.0; MAX_HYPER]; OSCILLATORS];
        let mut level = [0.0; OSCILLATORS];
        for (index, osc) in patch.osc.iter().enumerate() {
            if !osc.used {
                continue;
            }
            let mut pitch =
                base + osc.transpose + mods[DEST_OSC_PITCH + index] * MOD_PITCH_SEMITONES;
            if index % 2 == 1 && patch.pairs[index / 2].0 == PairMode::Sync {
                pitch += pair_amount[index / 2] * SYNC_RANGE_SEMITONES;
            }
            let step = hz(pitch) / patch.rate;
            let detune = (osc.detune + mods[DEST_DETUNE]).clamp(0.0, 1.0);
            let width = detune * detune * osc.range;
            for (saw, out) in steps[index].iter_mut().take(osc.count).enumerate() {
                *out = (step * ratio(osc.offsets[saw] * width)).min(MAX_STEP);
            }
            level[index] = (osc.level + mods[DEST_OSC_LEVEL + index]).clamp(0.0, 1.0);
        }
        let filters = std::array::from_fn(|index| {
            let filter = &patch.filters[index];
            let semitones = filter_env * filter.env_amount
                + (voice.key - KEY_CENTER) * filter.key_track
                + mods[DEST_CUTOFF[index]] * MOD_CUTOFF_SEMITONES;
            Coeffs::new(
                filter.kind,
                filter.cutoff * ratio(semitones),
                filter.resonance + mods[DEST_RESONANCE[index]],
                filter.drive,
                patch.rate,
            )
        });
        let position = (voice.pan + mods[DEST_PAN]).clamp(-1.0, 1.0);
        Self {
            steps,
            level,
            pair_amount,
            filters,
            pan: [(1.0 - position).sqrt(), (1.0 + position).sqrt()],
        }
    }
}
