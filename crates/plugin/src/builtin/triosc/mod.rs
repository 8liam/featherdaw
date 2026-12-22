//! Three band-limited oscillators, stereo unison and per-voice subtractive synthesis.

mod layout;
pub(super) use layout::layout;
mod params;

use super::factory::BuiltinFactory;
use super::instrument::*;
use super::segments::{self, Segmented};
use crate::config::CHANNELS;
use crate::{EventKind, NoteEvent, ParamId, ProcessBlock, ProcessSetup, Processor};

use params::{AMP, FILTER_ENV, MODE, PITCH_ENV, SPECS};

pub const TRIOSC_ID: &str = "openstudio.triosc";

const OSCILLATORS: usize = 3;
const UNISON: usize = 7;
const GLIDE: usize = 34;

pub(super) fn factory() -> BuiltinFactory {
    BuiltinFactory {
        info: info(TRIOSC_ID, "Tri Osc"),
        params: || descriptors(&SPECS),
        build: || Box::new(TriOsc::default()),
    }
}

#[derive(Clone, Copy, Default)]
struct Oscillator {
    wave: usize,
    phase: f64,
    tuning: f64,
    pan: [f64; CHANNELS],
}

struct Patch {
    oscillators: [[Oscillator; UNISON]; OSCILLATORS],
    unison: usize,
    amp: Adsr,
    filter_env: Adsr,
    pitch_env: PitchEnv,
    filter_mode: usize,
    filter_cutoff: f64,
    filter_damping: f64,
    filter_amount: f64,
    filter_tracking: f64,
    glide_step: f64,
    velocity: f64,
    gain: f64,
    rate: f64,
    /// Pitch bend as a frequency ratio.
    bend: f64,
}

impl Patch {
    fn new(params: &[f64; SPECS.len()], rate: f64) -> Self {
        let [mode, cutoff, resonance, amount, tracking] = std::array::from_fn(|i| params[22 + i]);
        let [count, spread, width, glide, _, velocity, gain] =
            std::array::from_fn(|i| params[31 + i]);
        let unison = count as usize;
        let oscillators = std::array::from_fn(|osc| {
            let [wave, coarse, fine, level, pan, phase] = params.as_chunks::<6>().0[osc];
            std::array::from_fn(|index| {
                if index >= unison {
                    return Oscillator::default();
                }
                let spread_position = if unison > 1 {
                    2.0 * index as f64 / (unison - 1) as f64 - 1.0
                } else {
                    0.0
                };
                let pan = (pan + spread_position * width).clamp(-1.0, 1.0);
                let volume = level / unison as f64;
                Oscillator {
                    wave: wave as usize,
                    phase,
                    tuning: ratio(coarse + (fine + spread * spread_position) * 0.01) / rate,
                    pan: [volume * (1.0 - pan).sqrt(), volume * (1.0 + pan).sqrt()],
                }
            })
        });
        Self {
            oscillators,
            unison,
            amp: Adsr::new(std::array::from_fn(|i| params[AMP.start + i]), rate),
            filter_env: Adsr::new(std::array::from_fn(|i| params[FILTER_ENV.start + i]), rate),
            pitch_env: PitchEnv::new(std::array::from_fn(|i| params[PITCH_ENV.start + i]), rate),
            filter_mode: mode as usize,
            filter_cutoff: cutoff,
            filter_damping: 2.0 - resonance * 1.83,
            filter_amount: amount,
            filter_tracking: tracking,
            glide_step: 1.0 / (glide * 0.001 * rate).max(1.0),
            velocity,
            gain,
            rate,
            bend: 1.0,
        }
    }
}

#[derive(Default)]
struct Voice {
    phase: [[f64; UNISON]; OSCILLATORS],
    noise: Noise,
    filter_env: Envelope,
    filters: [FilterState; CHANNELS],
    key: f64,
    target: f64,
    frequency: f64,
    glide_distance: f64,
    /// Frames since the pitch envelope last started.
    pitch_clock: f64,
}

impl Voice {
    fn start(&mut self, note: NoteEvent, from: f64) {
        *self = Self {
            phase: [[0.0, 0.14, 0.29, 0.43, 0.57, 0.71, 0.86]; OSCILLATORS],
            noise: Noise::seeded(u32::from(note.key) + u32::from(note.channel) * 128),
            key: from,
            frequency: hz(from),
            ..Self::default()
        };
        self.target = note.pitch();
        self.glide_distance = (self.target - self.key).abs();
        self.filter_env.trigger();
    }

    fn retarget(&mut self, pitch: f64, glide: bool) {
        self.target = pitch;
        if !glide {
            self.key = self.target;
            self.frequency = hz(self.target);
        }
        self.glide_distance = (self.target - self.key).abs();
    }

    fn next(&mut self, patch: &Patch) -> [f64; CHANNELS] {
        if self.key != self.target {
            let key_step = self.glide_distance * patch.glide_step;
            self.key += (self.target - self.key).clamp(-key_step, key_step);
            self.frequency = hz(self.key);
        }
        let frequency = if patch.pitch_env.sweeping(self.pitch_clock) {
            let sweep = ratio(patch.pitch_env.semitones(self.pitch_clock));
            self.pitch_clock += 1.0;
            self.frequency * sweep
        } else {
            self.frequency
        };
        let mut mix = [0.0; CHANNELS];
        for (oscillators, phases) in patch.oscillators.iter().zip(self.phase.iter_mut()) {
            for (osc, phase) in oscillators[..patch.unison].iter().zip(phases) {
                let step = (frequency * osc.tuning * patch.bend).min(0.45);
                let sample = oscillator(
                    osc.wave,
                    (*phase + osc.phase).fract(),
                    step,
                    &mut self.noise,
                );
                *phase = (*phase + step).fract();
                for (sample_out, gain) in mix.iter_mut().zip(osc.pan) {
                    *sample_out += sample * gain;
                }
            }
        }
        let env = self.filter_env.next(patch.filter_env);
        let cutoff = patch.filter_cutoff
            * ratio(env * patch.filter_amount + (self.key - 69.0) * patch.filter_tracking);
        let filter = Filter::new(cutoff, patch.filter_damping, patch.rate);
        std::array::from_fn(|ch| self.filters[ch].next(mix[ch], filter, patch.filter_mode))
    }
}

/// Most recent held key wins. The bounded stack also remembers fallback notes.
struct HeldNotes {
    notes: [Option<NoteEvent>; 128],
    len: usize,
}

impl Default for HeldNotes {
    fn default() -> Self {
        Self {
            notes: [None; 128],
            len: 0,
        }
    }
}

impl HeldNotes {
    fn push(&mut self, note: NoteEvent) {
        if self.len == self.notes.len() {
            self.notes.copy_within(1.., 0);
            self.len -= 1;
        }
        self.notes[self.len] = Some(note);
        self.len += 1;
    }

    fn remove(&mut self, note: NoteEvent) {
        let mut write = 0;
        for index in 0..self.len {
            let held = self.notes[index];
            if held.is_some_and(|held| !matches_note(held, note)) {
                self.notes[write] = held;
                write += 1;
            }
        }
        self.len = write;
    }

    fn last(&self) -> Option<NoteEvent> {
        self.len.checked_sub(1).and_then(|index| self.notes[index])
    }
}

struct TriOsc {
    rate: f64,
    params: [f64; SPECS.len()],
    voices: Voices<Voice>,
    held: HeldNotes,
    last_key: Option<f64>,
    /// Pitch bend in semitones.
    bend: f64,
}

impl Default for TriOsc {
    fn default() -> Self {
        Self {
            rate: DEFAULT_RATE,
            params: defaults(&SPECS),
            voices: Voices::default(),
            held: HeldNotes::default(),
            last_key: None,
            bend: 0.0,
        }
    }
}

impl TriOsc {
    fn glide(&self) -> bool {
        self.params[GLIDE] > 0.0
    }

    fn start(&mut self, note: NoteEvent) {
        let key = note.pitch();
        let glides = self.glide();
        let mode = self.params[MODE] as usize;
        if mode == 0 {
            let from = if glides {
                self.last_key.unwrap_or(key)
            } else {
                key
            };
            self.voices.start(note, 16).data.start(note, from);
        } else {
            let slot = &mut self.voices.slots[0];
            let connected = slot.amp.active() && !slot.amp.released();
            if !connected {
                slot.data.start(note, key);
            } else {
                slot.data.retarget(key, glides);
            }
            if mode == 1 || !connected {
                slot.amp.trigger();
                slot.data.filter_env.trigger();
                slot.data.pitch_clock = 0.0;
            }
            slot.note = Some(note);
        }
        self.last_key = Some(key);
    }

    fn stop(&mut self, note: NoteEvent) {
        if self.params[MODE] == 0.0 {
            self.voices.release(Some(note));
            return;
        }
        self.held.remove(note);
        if self.voices.slots[0]
            .note
            .is_some_and(|start| matches_note(start, note))
        {
            if let Some(next) = self.held.last() {
                self.start(next);
            } else {
                self.voices.release(Some(note));
            }
        }
    }
}

impl Segmented for TriOsc {
    fn event(&mut self, event: &EventKind) {
        match *event {
            EventKind::NoteOn(note) => {
                if self.params[MODE] != 0.0 {
                    self.held.push(note);
                }
                self.start(note);
            }
            EventKind::NoteOff(note) => self.stop(note),
            EventKind::AllNotesOff => {
                self.held.len = 0;
                self.last_key = None;
                self.voices.release(None);
            }
            EventKind::Param { id, value } => self.set_param(id, value),
            EventKind::NoteExpression(_) => {}
            EventKind::PitchBend { value, .. } => self.bend = bend_semitones(value),
        }
    }

    fn render(&mut self, _inputs: [&[f32]; CHANNELS], [left, right]: [&mut [f32]; CHANNELS]) {
        let mut patch = Patch::new(&self.params, self.rate);
        patch.bend = ratio(self.bend);
        left.fill(0.0);
        right.fill(0.0);
        for slot in &mut self.voices.slots {
            let Some(note) = slot.note else { continue };
            let velocity = 1.0 + patch.velocity * (f64::from(note.velocity.clamp(0.0, 1.0)) - 1.0);
            if slot.amp.released() {
                slot.data.filter_env.release();
            }
            for (left, right) in left.iter_mut().zip(right.iter_mut()) {
                if !slot.amp.active() {
                    break;
                }
                let level = slot.amp.next(patch.amp) * velocity * patch.gain;
                let [l, r] = slot.data.next(&patch);
                *left += (l * level) as f32;
                *right += (r * level) as f32;
            }
        }
        for sample in left.iter_mut().chain(right) {
            *sample = output(f64::from(*sample));
        }
    }
}

impl Processor for TriOsc {
    fn prepare(&mut self, setup: &ProcessSetup) {
        self.rate = f64::from(setup.sample_rate.max(1));
    }

    fn reset(&mut self) {
        self.voices = Voices::default();
        self.held.len = 0;
        self.last_key = None;
        self.bend = 0.0;
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        segments::run(self, block);
    }

    fn set_param(&mut self, id: ParamId, value: f64) {
        let mode = self.params[MODE];
        set(&SPECS, &mut self.params, id, value);
        if self.params[MODE] != mode {
            self.reset();
        }
    }
}
