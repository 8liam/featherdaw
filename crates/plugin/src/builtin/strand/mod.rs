//! Strand: a physical string model. Pluck mode is an extended Karplus-Strong
//! loop: a pick-position-combed noise burst circulates through a tuned
//! fractional delay with a damping filter. Bow mode drives a two-segment
//! waveguide through a stick-slip friction curve. A small bank of body
//! resonances colours the sum. Delay lines are allocated before playback.

mod config;
mod layout;
mod params;
#[cfg(test)]
mod tests;

pub use config::STRAND_ID;
pub(super) use layout::layout;

use std::f64::consts::TAU;

use super::factory::BuiltinFactory;
use super::instrument::*;
use super::segments::{self, Segmented};
use crate::config::CHANNELS;
use crate::{EventKind, NoteEvent, ParamId, ProcessBlock, ProcessSetup, Processor};
use config::*;
use params::*;

pub(super) fn factory() -> BuiltinFactory {
    BuiltinFactory {
        info: info(STRAND_ID, NAME),
        params: || descriptors(&SPECS),
        build: || Box::new(Strand::new(DEFAULT_RATE)),
    }
}

/// A circular delay line with a fixed capacity.
struct Line {
    data: Vec<f64>,
    write: usize,
}

impl Line {
    fn new(capacity: usize) -> Self {
        Self {
            data: vec![0.0; capacity],
            write: 0,
        }
    }

    /// The sample written `delay` frames ago, `delay` at least 1.
    fn read(&self, delay: usize) -> f64 {
        let len = self.data.len();
        self.data[(self.write + len - delay.clamp(1, len - 1)) % len]
    }

    fn push(&mut self, value: f64) {
        self.data[self.write] = if value.abs() < FLUSH { 0.0 } else { value };
        self.write = (self.write + 1) % self.data.len();
    }

    fn clear(&mut self) {
        self.data.fill(0.0);
    }
}

/// A first-order allpass interpolator and the two-tap damping filter.
#[derive(Clone, Copy, Default)]
struct LoopFilter {
    allpass_in: f64,
    allpass_out: f64,
    damping_in: f64,
}

impl LoopFilter {
    fn next(&mut self, input: f64, tuning: Tuning) -> f64 {
        let shifted = tuning.allpass * input + self.allpass_in - tuning.allpass * self.allpass_out;
        self.allpass_in = input;
        self.allpass_out = if shifted.abs() < FLUSH { 0.0 } else { shifted };
        let damped = (1.0 - tuning.blend) * shifted + tuning.blend * self.damping_in;
        self.damping_in = self.allpass_out;
        damped * tuning.gain
    }
}

/// Delay lengths and loop coefficients for one pitch.
#[derive(Clone, Copy, Default)]
struct Tuning {
    /// Whole frames of the loop (pluck) or bridge segment (bow).
    frames: usize,
    /// Whole frames of the neck segment (bow only).
    neck: usize,
    allpass: f64,
    blend: f64,
    gain: f64,
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Pluck,
    Bow,
}

struct Voice {
    note: Option<NoteEvent>,
    mode: Mode,
    released: bool,
    age: u64,
    /// Pluck loop, or the bridge segment when bowed.
    line: Line,
    /// The neck segment when bowed.
    neck: Line,
    filter: LoopFilter,
    /// Bow envelope, 0 to 1.
    bow: f64,
    follower: f64,
    velocity: f64,
}

impl Voice {
    fn new(capacity: usize) -> Self {
        Self {
            note: None,
            mode: Mode::Pluck,
            released: false,
            age: 0,
            line: Line::new(capacity),
            neck: Line::new(capacity),
            filter: LoopFilter::default(),
            bow: 0.0,
            follower: 0.0,
            velocity: 0.0,
        }
    }

    fn active(&self) -> bool {
        self.note.is_some()
    }
}

struct Strand {
    rate: f64,
    params: [f64; PARAM_COUNT],
    voices: Vec<Voice>,
    age: u64,
    noise: Noise,
    body: [FilterState; BODY_MODES.len()],
    /// Pitch bend in semitones.
    bend: f64,
}

impl Strand {
    fn new(rate: f64) -> Self {
        let capacity = (rate / LOWEST_HZ).ceil() as usize + DELAY_PAD;
        Self {
            rate,
            params: defaults(&SPECS),
            voices: (0..VOICES).map(|_| Voice::new(capacity)).collect(),
            age: 0,
            noise: Noise::default(),
            body: Default::default(),
            bend: 0.0,
        }
    }

    fn capacity(&self) -> usize {
        self.voices.first().map_or(0, |voice| voice.line.data.len())
    }

    /// Loop lengths and coefficients for a key, given the voice's state.
    fn tuning(&self, key: f64, mode: Mode, released: bool) -> Tuning {
        let period = self.rate / hz(key);
        let blend = MAX_BLEND * self.params[DAMPING];
        let omega = TAU / period;
        // Phase delay and gain of the two-tap filter at the fundamental.
        let (sin, cos) = omega.sin_cos();
        let real = 1.0 - blend + blend * cos;
        let imag = blend * sin;
        let filter_delay = imag.atan2(real) / omega;
        let magnitude = real.hypot(imag).max(1e-6);
        let limit = (self.capacity() - DELAY_PAD) as f64;
        let total = (period - filter_delay).clamp(2.0, limit);
        let decay_ms = if released && mode == Mode::Pluck {
            self.params[DECAY].min(self.params[RELEASE])
        } else {
            self.params[DECAY]
        };
        let gain =
            (0.001_f64.powf(period / (decay_ms * 0.001 * self.rate)) / magnitude).min(0.99999);
        let (bridge, neck) = match mode {
            Mode::Pluck => (total, 0),
            Mode::Bow => {
                let bridge = (total * self.params[POSITION]).max(1.0 + MIN_FRACTION);
                (bridge, (total - bridge).round().max(1.0) as usize)
            }
        };
        let frames = (bridge - MIN_FRACTION).floor().max(1.0);
        let fraction = bridge - frames;
        Tuning {
            frames: frames as usize,
            neck,
            allpass: (1.0 - fraction) / (1.0 + fraction),
            blend,
            gain,
        }
    }

    fn start(&mut self, note: NoteEvent) {
        let limit = (self.params[POLYPHONY] as usize).clamp(1, VOICES);
        let index = self.voices[..limit]
            .iter()
            .enumerate()
            .min_by_key(|(_, voice)| (voice.active(), !voice.released, voice.age))
            .map_or(0, |(index, _)| index);
        self.age = self.age.saturating_add(1);
        let mode = if self.params[MODE] as usize == MODE_BOW {
            Mode::Bow
        } else {
            Mode::Pluck
        };
        let velocity = f64::from(note.velocity.clamp(0.0, 1.0));
        let amount = 1.0 - self.params[VELOCITY] * (1.0 - velocity);
        let tuning = self.tuning(note.pitch() + self.bend, mode, false);
        let hardness = self.params[HARDNESS] * (0.5 + 0.5 * amount);
        let position = self.params[POSITION];
        let voice = &mut self.voices[index];
        voice.note = Some(note);
        voice.mode = mode;
        voice.released = false;
        voice.age = self.age;
        voice.filter = LoopFilter::default();
        voice.follower = 1.0;
        voice.velocity = amount;
        voice.bow = 0.0;
        voice.line.clear();
        voice.neck.clear();
        if mode == Mode::Pluck {
            excite(
                &mut voice.line,
                &mut self.noise,
                tuning.frames,
                hardness,
                position,
                amount,
            );
        }
    }

    fn release(&mut self, note: Option<NoteEvent>) {
        for voice in &mut self.voices {
            if note.is_none_or(|end| voice.note.is_some_and(|start| matches_note(start, end))) {
                voice.released = true;
            }
        }
    }
}

/// Writes a pluck into the `frames` loop samples about to be read: lowpassed
/// noise, combed at the pick position so that harmonic is missing, with its
/// mean removed and its peak normalized.
fn excite(
    line: &mut Line,
    noise: &mut Noise,
    frames: usize,
    hardness: f64,
    position: f64,
    level: f64,
) {
    let len = line.data.len();
    let start = (line.write + len - frames) % len;
    let index = |offset: usize| (start + offset) % len;
    let smoothing = SOFT_PICK * (1.0 - hardness);
    let mut state = 0.0;
    for offset in 0..frames {
        state = (1.0 - smoothing) * noise.next() + smoothing * state;
        line.data[index(offset)] = state;
    }
    let comb = ((position * frames as f64).round() as usize).clamp(1, frames.max(2) - 1);
    for offset in (comb..frames).rev() {
        line.data[index(offset)] -= line.data[index(offset - comb)];
    }
    let mean = (0..frames)
        .map(|offset| line.data[index(offset)])
        .sum::<f64>()
        / frames as f64;
    let peak = (0..frames)
        .map(|offset| (line.data[index(offset)] - mean).abs())
        .fold(0.0, f64::max)
        .max(1e-9);
    let scale = PLUCK_LEVEL * level / peak;
    for offset in 0..frames {
        let at = index(offset);
        line.data[at] = (line.data[at] - mean) * scale;
    }
}

/// Stick-slip friction: full grip near zero relative velocity, falling off
/// as the bow slips.
fn bow_table(difference: f64, slope: f64) -> f64 {
    (difference.abs() * slope + 0.75).powi(-4).min(1.0)
}

impl Segmented for Strand {
    fn event(&mut self, event: &EventKind) {
        match *event {
            EventKind::NoteOn(note) => self.start(note),
            EventKind::NoteOff(note) => self.release(Some(note)),
            EventKind::AllNotesOff => self.release(None),
            EventKind::Param { id, value } => self.set_param(id, value),
            EventKind::NoteExpression(_) => {}
            EventKind::PitchBend { value, .. } => self.bend = bend_semitones(value),
        }
    }

    fn render(&mut self, _inputs: [&[f32]; CHANNELS], [left, right]: [&mut [f32]; CHANNELS]) {
        left.fill(0.0);
        let attack = 1.0 / (self.params[BOW_ATTACK] * 0.001 * self.rate).max(1.0);
        let release = 1.0 / (self.params[BOW_RELEASE] * 0.001 * self.rate).max(1.0);
        let slope = 5.0 - 4.0 * self.params[BOW_PRESSURE];
        let speed = BOW_MIN_VELOCITY + BOW_VELOCITY_RANGE * self.params[BOW_SPEED];
        for index in 0..self.voices.len() {
            let Some(note) = self.voices[index].note else {
                continue;
            };
            let voice = &self.voices[index];
            let tuning = self.tuning(note.pitch() + self.bend, voice.mode, voice.released);
            let voice = &mut self.voices[index];
            for out in left.iter_mut() {
                let sample = match voice.mode {
                    Mode::Pluck => {
                        let delayed = voice.line.read(tuning.frames);
                        let value = voice.filter.next(delayed, tuning);
                        voice.line.push(value);
                        value
                    }
                    Mode::Bow => {
                        voice.bow = if voice.released {
                            (voice.bow - release).max(0.0)
                        } else {
                            (voice.bow + attack).min(1.0)
                        };
                        let bridge = -voice.filter.next(voice.line.read(tuning.frames), tuning);
                        let nut = -voice.neck.read(tuning.neck);
                        let difference = voice.bow * speed * voice.velocity - (bridge + nut);
                        let force = difference * bow_table(difference, slope);
                        voice.neck.push(bridge + force);
                        voice.line.push(nut + force);
                        -bridge * BOW_GAIN
                    }
                };
                voice.follower = sample.abs().max(voice.follower * FOLLOWER_FALL);
                *out += sample as f32;
            }
            let bowing = voice.mode == Mode::Bow && voice.bow > 0.0;
            if voice.follower < SILENCE && !bowing {
                voice.note = None;
                voice.line.clear();
                voice.neck.clear();
            }
        }
        let size = ratio(12.0 * BODY_OCTAVES * (self.params[BODY_SIZE] - 0.5));
        let filters =
            BODY_MODES.map(|(hz, gain)| (Filter::new(hz * size, BODY_DAMPING, self.rate), gain));
        let mix = self.params[BODY_MIX];
        let level = self.params[LEVEL];
        for (left, right) in left.iter_mut().zip(right) {
            let dry = f64::from(*left);
            let mut body = 0.0;
            for (state, (filter, gain)) in self.body.iter_mut().zip(filters) {
                body += state.next(dry, filter, 2) * gain;
                state.flush(FLUSH);
            }
            let wet = (1.0 - mix) * dry + mix * BODY_GAIN * body;
            *left = output(wet * level);
            *right = *left;
        }
    }
}

impl Processor for Strand {
    fn prepare(&mut self, setup: &ProcessSetup) {
        let rate = f64::from(setup.sample_rate.max(1));
        if rate != self.rate || self.voices.is_empty() {
            let params = self.params;
            *self = Self::new(rate);
            self.params = params;
        }
    }

    fn reset(&mut self) {
        for voice in &mut self.voices {
            voice.note = None;
            voice.line.clear();
            voice.neck.clear();
        }
        self.body = Default::default();
        self.bend = 0.0;
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        segments::run(self, block);
    }

    fn set_param(&mut self, id: ParamId, value: f64) {
        set(&SPECS, &mut self.params, id, value);
    }
}
