//! Hex FM: six sine operators, any of which can phase- or ring-modulate any
//! other through a 6 by 6 matrix whose diagonal is per-operator feedback.
//! Each operator has its own ratio or fixed frequency and envelope; a
//! filter with its own envelope follows the mix.

mod config;
mod layout;
mod params;
#[cfg(test)]
mod tests;

pub use config::HEXFM_ID;
pub(super) use layout::layout;

use std::f64::consts::TAU;

use super::factory::BuiltinFactory;
use super::instrument::*;
use super::segments::{self, Segmented};
use crate::config::CHANNELS;
use crate::{EventKind, ParamId, ProcessBlock, ProcessSetup, Processor};
use config::*;
use params::*;

pub(super) fn factory() -> BuiltinFactory {
    BuiltinFactory {
        info: info(HEXFM_ID, NAME),
        params: || descriptors(&SPECS),
        build: || Box::new(HexFm::new()),
    }
}

#[derive(Default)]
struct Voice {
    phases: [f64; OPERATORS],
    envelopes: [Envelope; OPERATORS],
    /// Each operator's last two outputs, newest first.
    previous: [[f64; 2]; OPERATORS],
    filter_env: Envelope,
    filter: FilterState,
}

struct HexFm {
    rate: f64,
    params: [f64; PARAM_COUNT],
    voices: Voices<Voice>,
    /// Pitch bend in semitones.
    bend: f64,
}

/// Values read once per render from the parameters.
struct Patch {
    ratios: [f64; OPERATORS],
    fixed: [Option<f64>; OPERATORS],
    levels: [f64; OPERATORS],
    velocity: [f64; OPERATORS],
    ring: [f64; OPERATORS],
    envelopes: [Adsr; OPERATORS],
    matrix: [[f64; OPERATORS]; OPERATORS],
    gate: Adsr,
    filter_mode: Option<usize>,
    filter_env: Adsr,
}

impl HexFm {
    fn new() -> Self {
        Self {
            rate: DEFAULT_RATE,
            params: defaults(&SPECS),
            voices: Voices::default(),
            bend: 0.0,
        }
    }

    fn op(&self, op: usize, field: usize) -> f64 {
        self.params[op * OP_STRIDE + field]
    }

    fn patch(&self) -> Patch {
        let op = |field| std::array::from_fn(|index| self.op(index, field));
        let envelopes = std::array::from_fn(|index| {
            let base = index * OP_STRIDE + OP_ATTACK;
            Adsr::new(
                [0, 1, 2, 3].map(|offset| self.params[base + offset]),
                self.rate,
            )
        });
        let longest = (0..OPERATORS)
            .map(|index| self.op(index, OP_ATTACK + 3))
            .fold(0.0, f64::max);
        let ratios = std::array::from_fn(|index| {
            self.op(index, OP_RATIO) * ratio(self.op(index, OP_FINE) / 100.0)
        });
        let fixed = std::array::from_fn(|index| {
            (self.op(index, OP_FIXED) >= 0.5).then(|| self.op(index, OP_FIXED_FREQ))
        });
        let matrix = std::array::from_fn(|dest| {
            std::array::from_fn(|source| {
                self.params[MATRIX + dest * OPERATORS + source] * MAX_INDEX / TAU
            })
        });
        let mode = self.params[FILTER_TYPE] as usize;
        Patch {
            ratios,
            fixed,
            levels: op(OP_LEVEL),
            velocity: op(OP_VELOCITY),
            ring: op(OP_RING),
            envelopes,
            matrix,
            gate: Adsr::new([GATE_ATTACK_MS, 1.0, 1.0, longest], self.rate),
            filter_mode: mode.checked_sub(1),
            filter_env: Adsr::new(
                [0, 1, 2, 3].map(|offset| self.params[FILTER_ATTACK + offset]),
                self.rate,
            ),
        }
    }

    fn shape(&self) -> FilterShape {
        FilterShape {
            cutoff: self.params[FILTER_CUTOFF],
            key_track: self.params[FILTER_KEY],
            env_amount: self.params[FILTER_ENV],
            damping: 2.0 - (2.0 - MIN_DAMPING) * self.params[FILTER_RESONANCE],
            rate: self.rate,
        }
    }
}

/// The filter's parameters, to compute its coefficients per voice.
#[derive(Clone, Copy)]
struct FilterShape {
    cutoff: f64,
    key_track: f64,
    env_amount: f64,
    damping: f64,
    rate: f64,
}

impl FilterShape {
    /// The filter for a key and envelope level.
    fn at(self, key: f64, env: f64) -> Filter {
        let semitones = (key - KEY_PIVOT) * self.key_track + env * self.env_amount;
        Filter::new(self.cutoff * ratio(semitones), self.damping, self.rate)
    }
}

impl Segmented for HexFm {
    fn event(&mut self, event: &EventKind) {
        match *event {
            EventKind::NoteOn(note) => {
                let limit = self.params[POLYPHONY] as usize;
                let voice = &mut self.voices.start(note, limit).data;
                for envelope in &mut voice.envelopes {
                    envelope.trigger();
                }
                voice.filter_env.trigger();
            }
            EventKind::NoteOff(note) => self.voices.release(Some(note)),
            EventKind::AllNotesOff => self.voices.release(None),
            EventKind::Param { id, value } => self.set_param(id, value),
            EventKind::NoteExpression(_) => {}
            EventKind::PitchBend { value, .. } => self.bend = bend_semitones(value),
        }
    }

    fn render(&mut self, _inputs: [&[f32]; CHANNELS], [left, right]: [&mut [f32]; CHANNELS]) {
        let patch = self.patch();
        let shape = self.shape();
        let gain = self.params[LEVEL];
        left.fill(0.0);
        for index in 0..self.voices.slots.len() {
            let slot = &self.voices.slots[index];
            let Some(note) = slot.note else { continue };
            if !slot.amp.active() {
                continue;
            }
            let velocity = f64::from(note.velocity.clamp(0.0, 1.0));
            let key = note.pitch() + self.bend;
            let base = hz(key);
            let steps: [f64; OPERATORS] = std::array::from_fn(|op| {
                patch.fixed[op].unwrap_or(base * patch.ratios[op]) / self.rate
            });
            let scale: [f64; OPERATORS] =
                std::array::from_fn(|op| 1.0 - patch.velocity[op] * (1.0 - velocity));
            let mut filter = shape.at(key, 0.0);
            let slot = &mut self.voices.slots[index];
            if slot.amp.released() {
                for envelope in &mut slot.data.envelopes {
                    envelope.release();
                }
                slot.data.filter_env.release();
            }
            for (frame, out) in left.iter_mut().enumerate() {
                if !slot.amp.active() {
                    break;
                }
                slot.amp.next(patch.gate);
                let voice = &mut slot.data;
                let filter_level = voice.filter_env.next(patch.filter_env);
                if patch.filter_mode.is_some() && frame % FILTER_INTERVAL == 0 {
                    filter = shape.at(key, filter_level);
                }
                let mut current = [0.0; OPERATORS];
                let mut mix = 0.0;
                for op in 0..OPERATORS {
                    let row = &patch.matrix[op];
                    let mut modulation = 0.0;
                    for (source, &amount) in row.iter().enumerate() {
                        if amount == 0.0 {
                            continue;
                        }
                        let input = match source.cmp(&op) {
                            std::cmp::Ordering::Less => current[source],
                            std::cmp::Ordering::Equal => {
                                0.5 * (voice.previous[op][0] + voice.previous[op][1])
                            }
                            std::cmp::Ordering::Greater => voice.previous[source][0],
                        };
                        modulation += amount * input;
                    }
                    let level = voice.envelopes[op].next(patch.envelopes[op]) * scale[op];
                    let step = steps[op];
                    let mut value = if step < MAX_STEP {
                        sine(voice.phases[op] + modulation) * level
                    } else {
                        0.0
                    };
                    let ring = patch.ring[op];
                    if ring > 0.0 {
                        let carrier = (modulation * TAU / MAX_INDEX).clamp(-1.0, 1.0);
                        value *= 1.0 - ring + ring * carrier;
                    }
                    voice.phases[op] = (voice.phases[op] + step.min(MAX_STEP)).fract();
                    current[op] = value;
                    mix += value * patch.levels[op];
                }
                for op in 0..OPERATORS {
                    voice.previous[op] = [current[op], voice.previous[op][0]];
                }
                if let Some(mode) = patch.filter_mode {
                    mix = voice.filter.next(mix, filter, mode);
                    voice.filter.flush(FLUSH);
                }
                *out += (mix * gain) as f32;
            }
            // The voice ends once every audible operator has finished.
            let voice = &slot.data;
            let audible = (0..OPERATORS)
                .filter(|&op| patch.levels[op] > 0.0)
                .any(|op| voice.envelopes[op].active());
            if !audible && slot.amp.released() {
                slot.amp = Envelope::default();
            }
        }
        for (left, right) in left.iter_mut().zip(right) {
            *left = output(f64::from(*left));
            *right = *left;
        }
    }
}

impl Processor for HexFm {
    fn prepare(&mut self, setup: &ProcessSetup) {
        self.rate = f64::from(setup.sample_rate.max(1));
    }

    fn reset(&mut self) {
        self.voices = Voices::default();
        self.bend = 0.0;
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        segments::run(self, block);
    }

    fn set_param(&mut self, id: ParamId, value: f64) {
        set(&SPECS, &mut self.params, id, value);
    }
}
