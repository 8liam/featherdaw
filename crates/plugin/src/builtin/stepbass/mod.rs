//! Step Bass: a monophonic bass voice (saw or square into a resonant
//! four-pole ladder with an accent-aware decay envelope and slide) with a
//! built-in 16-step sequencer. Each step has a note offset, on, accent and
//! slide. While a key is held the pattern plays, transposed to that key; it
//! follows the song position when the transport plays, and runs from the
//! key press at the last known tempo when it is stopped.

mod config;
mod layout;
mod params;
#[cfg(test)]
mod tests;

pub use config::STEPBASS_ID;
pub(super) use layout::layout;

use std::f64::consts::PI;

use super::dsp::DcBlocker;
use super::factory::BuiltinFactory;
use super::instrument::*;
use super::segments::{self, Segmented};
use crate::config::CHANNELS;
use crate::{EventKind, NoteEvent, ParamId, ProcessBlock, ProcessSetup, Processor, TransportInfo};
use config::*;
use params::*;

pub(super) fn factory() -> BuiltinFactory {
    BuiltinFactory {
        info: info(STEPBASS_ID, NAME),
        params: || descriptors(&SPECS),
        build: || Box::new(StepBass::new()),
    }
}

/// One step of the pattern, read from the parameters.
#[derive(Clone, Copy)]
struct Step {
    note: f64,
    on: bool,
    accent: bool,
    slide: bool,
}

struct StepBass {
    rate: f64,
    params: [f64; PARAM_COUNT],
    /// Held keys, oldest first, each with the pitch it plays at (its key
    /// plus its fine pitch).
    held: [(u8, f64); HELD_KEYS],
    held_len: usize,
    /// The block's transport and the frame within the block being rendered.
    transport: TransportInfo,
    cursor: usize,
    tempo: f64,
    /// Beats since the first key press, while the transport is stopped.
    free_beats: f64,
    last_step: Option<i64>,
    /// The step now sounding, if any.
    current: Option<Step>,
    // Voice.
    noise: Noise,
    phase: f64,
    pitch: f64,
    target: f64,
    sliding: bool,
    gate: bool,
    amp: f64,
    filter_env: f64,
    accent: f64,
    ladder: [f64; 4],
    feedback: f64,
    /// Pitch bend in semitones.
    bend: f64,
    /// Removes the offset the saturating ladder leaves on a saw.
    dc: DcBlocker,
    /// Absolute frame of each note start, for the timing tests.
    #[cfg(test)]
    onsets: Vec<usize>,
    #[cfg(test)]
    frame: usize,
}

impl StepBass {
    fn new() -> Self {
        Self {
            rate: DEFAULT_RATE,
            params: defaults(&SPECS),
            held: [(0, 0.0); HELD_KEYS],
            held_len: 0,
            transport: TransportInfo::default(),
            cursor: 0,
            tempo: FALLBACK_TEMPO,
            free_beats: 0.0,
            last_step: None,
            current: None,
            noise: Noise::default(),
            phase: 0.0,
            pitch: 0.0,
            target: 0.0,
            sliding: false,
            gate: false,
            amp: 0.0,
            filter_env: 0.0,
            accent: 0.0,
            ladder: [0.0; 4],
            feedback: 0.0,
            bend: 0.0,
            dc: dc_blocker(DEFAULT_RATE),
            #[cfg(test)]
            onsets: Vec::with_capacity(64),
            #[cfg(test)]
            frame: 0,
        }
    }

    fn sequencing(&self) -> bool {
        self.params[SEQUENCER] >= 0.5
    }

    fn step(&self, index: usize) -> Step {
        let base = STEP + index * STEP_STRIDE;
        Step {
            note: self.params[base + STEP_NOTE],
            on: self.params[base + STEP_ON] >= 0.5,
            accent: self.params[base + STEP_ACCENT] >= 0.5,
            slide: self.params[base + STEP_SLIDE] >= 0.5,
        }
    }

    fn last_key(&self) -> Option<(u8, f64)> {
        self.held_len.checked_sub(1).map(|last| self.held[last])
    }

    fn press(&mut self, key: u8, pitch: f64) {
        self.remove(key);
        if self.held_len == HELD_KEYS {
            self.held.copy_within(1.., 0);
            self.held_len -= 1;
        }
        self.held[self.held_len] = (key, pitch);
        self.held_len += 1;
    }

    fn remove(&mut self, key: u8) {
        if let Some(at) = self.held[..self.held_len]
            .iter()
            .position(|&(held, _)| held == key)
        {
            self.held.copy_within(at + 1..self.held_len, at);
            self.held_len -= 1;
        }
    }

    /// Starts a note, or glides to it without retriggering when `slide` and
    /// a note is already sounding.
    fn trigger(&mut self, key: f64, accent: bool, slide: bool) {
        self.target = key + self.params[TUNE];
        if slide && self.gate {
            self.sliding = true;
            return;
        }
        self.sliding = false;
        self.pitch = self.target;
        self.gate = true;
        self.filter_env = 1.0;
        self.accent = if accent { self.params[ACCENT] } else { 0.0 };
        #[cfg(test)]
        if self.onsets.len() < self.onsets.capacity() {
            self.onsets.push(self.frame);
        }
    }

    fn note_on(&mut self, note: NoteEvent) {
        let legato = self.held_len > 0;
        self.press(note.key, note.pitch());
        if self.sequencing() {
            if !legato {
                self.last_step = None;
                self.free_beats = 0.0;
            }
            return;
        }
        self.trigger(note.pitch(), note.velocity >= ACCENT_VELOCITY, legato);
    }

    fn note_off(&mut self, note: NoteEvent) {
        let was = self.last_key().map(|(key, _)| key);
        self.remove(note.key);
        match self.last_key() {
            None => {
                self.gate = false;
                self.last_step = None;
                self.current = None;
            }
            Some((_, pitch)) if !self.sequencing() && was == Some(note.key) => {
                self.trigger(pitch, false, true);
            }
            Some(_) => {}
        }
    }

    /// Forgets every held key and closes the gate.
    fn release_all(&mut self) {
        self.held_len = 0;
        self.gate = false;
        self.last_step = None;
        self.current = None;
    }

    /// Advances the sequencer by one frame, starting or ending notes on the
    /// step grid.
    fn sequence(&mut self) {
        let Some((_, root)) = self.last_key() else {
            return;
        };
        let per_frame = self.tempo / SECONDS_PER_MINUTE / self.rate;
        let beats = if self.transport.playing && self.transport.tempo > 0.0 {
            self.transport.position_beats + self.cursor as f64 * per_frame
        } else {
            let beats = self.free_beats;
            self.free_beats += per_frame;
            beats
        };
        let step_beats = RATE_BEATS[(self.params[RATE] as usize).min(RATE_BEATS.len() - 1)];
        let position = beats / step_beats + GRID_EPSILON;
        let index = position.floor() as i64;
        if self.last_step != Some(index) {
            self.last_step = Some(index);
            let length = (self.params[LENGTH] as i64).clamp(1, STEPS as i64);
            let step = self.step(index.rem_euclid(length) as usize);
            let tied = self
                .current
                .is_some_and(|previous| previous.on && previous.slide);
            if step.on {
                self.trigger(root + step.note, step.accent, tied);
            } else {
                self.gate = false;
            }
            self.current = Some(step);
            return;
        }
        let gate = self.params[GATE];
        if let Some(step) = self.current
            && step.on
            && !step.slide
            && gate < FULL_GATE
            && position - index as f64 >= gate
        {
            self.gate = false;
        }
    }

    /// One frame of the voice before the amp envelope, which `render`
    /// applies after the output stage; zero once the envelope has closed.
    fn voice(&mut self) -> f64 {
        if self.sliding {
            let time = self.params[SLIDE] * 0.001 * self.rate;
            self.pitch += (self.target - self.pitch) * (1.0 - (-1.0 / time.max(1.0)).exp());
        }
        let attack = 1.0 / (AMP_ATTACK_MS * 0.001 * self.rate).max(1.0);
        let release = 1.0 / (AMP_RELEASE_MS * 0.001 * self.rate).max(1.0);
        self.amp = if self.gate {
            (self.amp + attack).min(1.0)
        } else {
            (self.amp - release).max(0.0)
        };
        if self.amp == 0.0 {
            self.ladder = [0.0; 4];
            self.feedback = 0.0;
            self.dc.reset();
            return 0.0;
        }
        let step = (hz(self.pitch + self.bend) / self.rate).min(0.45);
        let wave = if self.params[WAVE] as usize == 0 {
            2
        } else {
            3
        };
        let raw = oscillator(wave, self.phase, step, &mut self.noise);
        self.phase = (self.phase + step).fract();
        let decay_ms = self.params[DECAY] * (1.0 - ACCENT_DECAY * self.accent);
        self.filter_env *= decay(decay_ms, self.rate);
        if self.filter_env < FLUSH {
            self.filter_env = 0.0;
        }
        let sweep = self.params[ENV_MOD] * ENV_RANGE + self.accent * ACCENT_SWEEP;
        let cutoff = (self.params[CUTOFF] * ratio(self.filter_env * sweep))
            .clamp(MIN_CUTOFF, MAX_CUTOFF * self.rate);
        let g = (PI * cutoff / self.rate).tan();
        let coefficient = g / (1.0 + g);
        let resonance = self.params[RESONANCE] * MAX_FEEDBACK;
        let drive = 1.0 + self.params[DRIVE] * DRIVE_RANGE;
        let mut signal = (raw * drive - resonance * self.feedback).tanh();
        for state in &mut self.ladder {
            let v = (signal - *state) * coefficient;
            signal = v + *state;
            *state = signal + v;
            if state.abs() < FLUSH {
                *state = 0.0;
            }
        }
        self.feedback = signal;
        let compensation = 1.0 + 0.25 * resonance;
        signal * compensation * (1.0 + self.accent * ACCENT_LEVEL) * OUTPUT_GAIN
    }
}

fn dc_blocker(rate: f64) -> DcBlocker {
    let mut dc = DcBlocker::new();
    dc.set_rate(rate);
    dc
}

impl Segmented for StepBass {
    fn event(&mut self, event: &EventKind) {
        match *event {
            EventKind::NoteOn(note) => self.note_on(note),
            EventKind::NoteOff(note) => self.note_off(note),
            EventKind::AllNotesOff => self.release_all(),
            EventKind::Param { id, value } => self.set_param(id, value),
            EventKind::NoteExpression(_) => {}
            EventKind::PitchBend { value, .. } => self.bend = bend_semitones(value),
        }
    }

    fn render(&mut self, _inputs: [&[f32]; CHANNELS], [left, right]: [&mut [f32]; CHANNELS]) {
        let level = self.params[LEVEL];
        for (left, right) in left.iter_mut().zip(right) {
            if self.sequencing() {
                self.sequence();
            }
            let voice = self.voice();
            // The saturating ladder and output stage turn the asymmetric
            // saw into an offset; the blocker removes it before the amp
            // envelope, so a released note still ends in exact silence.
            // Removing the offset can push a clipped wave past full scale.
            let shaped = self.dc.process(output(voice * level)).clamp(-1.0, 1.0);
            *left = shaped * self.amp as f32;
            *right = *left;
            self.cursor += 1;
            #[cfg(test)]
            {
                self.frame += 1;
            }
        }
    }
}

impl Processor for StepBass {
    fn prepare(&mut self, setup: &ProcessSetup) {
        self.rate = f64::from(setup.sample_rate.max(1));
        self.dc = dc_blocker(self.rate);
    }

    fn reset(&mut self) {
        let params = self.params;
        let rate = self.rate;
        *self = Self::new();
        self.params = params;
        self.rate = rate;
        self.dc = dc_blocker(rate);
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        // Keys held when the transport stops were the song's, or live keys
        // the host releases on stop. Should a note off go missing, the
        // pattern must not keep looping on its own while stopped.
        if self.transport.playing && !block.transport.playing {
            self.release_all();
        }
        self.transport = block.transport;
        if block.transport.tempo > 0.0 {
            self.tempo = block.transport.tempo;
        }
        self.cursor = 0;
        segments::run(self, block);
    }

    fn set_param(&mut self, id: ParamId, value: f64) {
        set(&SPECS, &mut self.params, id, value);
    }
}
