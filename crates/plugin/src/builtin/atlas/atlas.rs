//! The Atlas processor: up to four layers of multisampled patches sharing one
//! voice pool, then chorus, delay and reverb.
//!
//! Envelope rule: a layer set to "Patch" uses each region's own envelope
//! (SFZ `ampeg_*`, SF2 volume envelope, or the built-in patch's); a layer
//! set to "Layer" uses that layer's ADSR for every region.

use std::sync::Arc;

use super::config::*;
use super::fx::Fx;
use super::params::SPECS;
use super::patch::{EnvSpec, LoopMode, Patch};
use super::voice::{Envelope, Voice};
use crate::builtin::instrument::{
    DEFAULT_RATE, Filter, VoiceExpression, defaults, matches_note, output, ratio, set,
};
use crate::builtin::segments::{self, Segmented};
use crate::config::CHANNELS;
use crate::{EventKind, NoteEvent, ParamId, ProcessBlock, ProcessSetup, Processor};

/// Gliding stops once the pitch is this close to its target, in keys.
const GLIDE_DONE: f64 = 1.0e-4;
const MS: f64 = 0.001;

pub(super) struct Atlas {
    patches: [Option<Arc<Patch>>; ATLAS_LAYERS],
    params: [f64; PARAM_COUNT],
    rate: f64,
    voices: [Voice; MAX_VOICES],
    age: u64,
    /// Notes started per key, for round robin.
    round_robin: [u32; KEYS],
    /// Held keys in mono and legato modes, oldest first.
    held: [Option<NoteEvent>; HELD_KEYS],
    /// Last key played, where the next note glides from.
    last_key: Option<f64>,
    /// Live pitch bend, -1.0 to 1.0.
    bend: f64,
    fx: Fx,
}

impl Atlas {
    pub(super) fn new(patches: [Option<Arc<Patch>>; ATLAS_LAYERS], fx: Fx) -> Self {
        Self {
            patches,
            params: defaults(&SPECS),
            rate: DEFAULT_RATE,
            voices: [Voice::default(); MAX_VOICES],
            age: 0,
            round_robin: [0; KEYS],
            held: [None; HELD_KEYS],
            last_key: None,
            bend: 0.0,
            fx,
        }
    }

    /// Pitch of every sounding voice, for tests.
    #[cfg(test)]
    pub(super) fn voice_pitches(&self) -> Vec<f64> {
        self.voices
            .iter()
            .filter(|voice| voice.active() && !voice.env.released())
            .map(|voice| voice.pitch)
            .collect()
    }

    fn layer(&self, layer: usize, offset: usize) -> f64 {
        self.params[LAYER_BASE + layer * LAYER_STRIDE + offset]
    }

    fn mode(&self) -> usize {
        self.params[VOICE_MODE] as usize
    }

    fn envelope(&self, layer: usize, region: EnvSpec) -> EnvSpec {
        if self.layer(layer, L_ENVELOPE) as usize == ENVELOPE_LAYER {
            EnvSpec {
                delay: 0.0,
                attack: self.layer(layer, L_ATTACK) * MS,
                hold: 0.0,
                decay: self.layer(layer, L_DECAY) * MS,
                sustain: self.layer(layer, L_SUSTAIN),
                release: self.layer(layer, L_RELEASE) * MS,
            }
        } else {
            region
        }
    }

    /// A free voice slot inside the polyphony limit, else the oldest
    /// releasing one, else the oldest.
    fn slot(&mut self) -> usize {
        let limit = (self.params[POLYPHONY] as usize).clamp(1, MAX_VOICES);
        self.voices[..limit]
            .iter()
            .enumerate()
            .min_by_key(|(_, voice)| (voice.active(), !voice.env.released(), voice.age))
            .map_or(0, |(index, _)| index)
    }

    /// Starts every region of every layer that `note` plays.
    fn start(&mut self, note: NoteEvent, glide_from: Option<f64>) {
        let key = note.key.min(MAX_KEY);
        // The played pitch: the key plus the note's fine pitch.
        let played = f64::from(key) + (note.pitch() - f64::from(note.key));
        let velocity = (note.velocity.clamp(0.0, 1.0) * MAX_VELOCITY)
            .round()
            .clamp(1.0, MAX_VELOCITY) as u8;
        let count = self.round_robin[usize::from(key)];
        self.round_robin[usize::from(key)] = count.wrapping_add(1);
        let glide = self.params[GLIDE] > 0.0;
        for layer in 0..ATLAS_LAYERS {
            let Some(patch) = self.patches[layer].clone() else {
                continue;
            };
            let low = self.layer(layer, L_KEY_LOW) as u8;
            let high = self.layer(layer, L_KEY_HIGH) as u8;
            if !(low..=high).contains(&key) || self.layer(layer, L_VOLUME) <= 0.0 {
                continue;
            }
            let transpose = self.layer(layer, L_TRANSPOSE);
            let lookup = (f64::from(key) + transpose).clamp(0.0, f64::from(MAX_KEY)) as u8;
            for (index, region) in patch.regions.iter().enumerate() {
                let turn = count % region.seq_length.max(1) + 1;
                if !region.matches(lookup, velocity) || turn != region.seq_position {
                    continue;
                }
                if region.group != 0 {
                    for voice in &mut self.voices {
                        if voice.active() && voice.layer == layer && voice.off_by == region.group {
                            voice.note_off(true);
                        }
                    }
                }
                let target = played + transpose;
                let pitch = match glide_from {
                    Some(from) if glide => from + transpose,
                    _ => target,
                };
                let env = self.envelope(layer, region.env);
                self.age = self.age.wrapping_add(1);
                let slot = self.slot();
                self.voices[slot] = Voice {
                    note: Some(note),
                    layer,
                    region: index,
                    off_by: region.off_by,
                    one_shot: region.loop_mode == LoopMode::OneShot,
                    loop_mode: region.loop_mode,
                    position: region.offset as f64,
                    pitch,
                    target,
                    expression: VoiceExpression::default(),
                    env: Envelope::start(env, self.rate),
                    filters: Default::default(),
                    gain: region.gain * f64::from(note.velocity.clamp(0.0, 1.0)),
                    age: self.age,
                };
            }
        }
        self.last_key = Some(played);
    }

    /// Moves every sounding voice to `note` without retriggering.
    fn retarget(&mut self, note: NoteEvent) {
        let from = self.last_key;
        for voice in &mut self.voices {
            if voice.active() && !voice.env.released() {
                let transpose = self.params[LAYER_BASE + voice.layer * LAYER_STRIDE + L_TRANSPOSE];
                voice.target = note.pitch() + transpose;
                if self.params[GLIDE] <= 0.0 || from.is_none() {
                    voice.pitch = voice.target;
                }
                voice.note = Some(note);
                voice.expression = VoiceExpression::default();
            }
        }
        self.last_key = Some(note.pitch());
    }

    fn sounding(&self) -> bool {
        self.voices
            .iter()
            .any(|voice| voice.active() && !voice.env.released())
    }

    fn release_all(&mut self, force: bool) {
        for voice in &mut self.voices {
            voice.note_off(force);
        }
    }

    fn note_on(&mut self, note: NoteEvent) {
        let mode = self.mode();
        if mode != MODE_MONO && mode != MODE_LEGATO {
            self.start(note, self.last_key);
            return;
        }
        let legato =
            mode == MODE_LEGATO && self.held.iter().any(Option::is_some) && self.sounding();
        self.hold(note);
        if legato {
            self.retarget(note);
        } else {
            self.release_all(false);
            self.start(note, self.last_key);
        }
    }

    fn note_off(&mut self, note: NoteEvent) {
        let mode = self.mode();
        if mode == MODE_MONO || mode == MODE_LEGATO {
            let current = self.held.iter().rev().flatten().next().copied();
            self.unhold(note);
            let playing = current.is_some_and(|held| matches_note(held, note));
            let previous = self.held.iter().rev().flatten().next().copied();
            match (playing, previous) {
                (true, Some(previous)) if mode == MODE_LEGATO => {
                    self.retarget(previous);
                    return;
                }
                (true, Some(previous)) => {
                    self.release_all(false);
                    self.start(previous, self.last_key);
                    return;
                }
                _ => {}
            }
        }
        for voice in &mut self.voices {
            if voice.note.is_some_and(|start| matches_note(start, note)) {
                voice.note_off(false);
            }
        }
    }

    fn hold(&mut self, note: NoteEvent) {
        self.unhold(note);
        if self.held.iter().all(Option::is_some) {
            self.held.rotate_left(1);
            self.held[HELD_KEYS - 1] = None;
        }
        if let Some(slot) = self.held.iter_mut().find(|slot| slot.is_none()) {
            *slot = Some(note);
        }
    }

    fn unhold(&mut self, note: NoteEvent) {
        let mut kept = [None; HELD_KEYS];
        let mut count = 0;
        for held in self.held.iter().flatten() {
            if held.key != note.key {
                kept[count] = Some(*held);
                count += 1;
            }
        }
        self.held = kept;
    }
}

impl Segmented for Atlas {
    fn event(&mut self, event: &EventKind) {
        match *event {
            EventKind::NoteOn(note) => self.note_on(note),
            EventKind::NoteOff(note) => self.note_off(note),
            EventKind::AllNotesOff => {
                self.held = [None; HELD_KEYS];
                self.release_all(true);
            }
            EventKind::Param { id, value } => self.set_param(id, value),
            EventKind::NoteExpression(ref event) => {
                for voice in &mut self.voices {
                    if !voice.env.released() && voice.note.is_some_and(|note| event.is_for(&note)) {
                        voice.expression.apply(event);
                    }
                }
            }
            EventKind::PitchBend { value, .. } => self.bend = f64::from(value.clamp(-1.0, 1.0)),
        }
    }

    fn render(&mut self, _inputs: [&[f32]; CHANNELS], [left, right]: [&mut [f32]; CHANNELS]) {
        left.fill(0.0);
        right.fill(0.0);
        let bend = self.bend * self.params[BEND_RANGE];
        let level = self.params[LEVEL];
        let glide_coef = {
            let frames = (self.params[GLIDE] * MS * self.rate).max(1.0);
            1.0 - RELEASE_FLOOR.powf(1.0 / frames)
        };
        let params = &self.params;
        let layer =
            |layer: usize, offset: usize| params[LAYER_BASE + layer * LAYER_STRIDE + offset];
        for voice in &mut self.voices {
            if !voice.active() {
                continue;
            }
            let Some(patch) = &self.patches[voice.layer] else {
                voice.stop();
                continue;
            };
            let Some(region) = patch.regions.get(voice.region) else {
                voice.stop();
                continue;
            };
            let Some(sample) = patch.samples.get(region.sample) else {
                voice.stop();
                continue;
            };
            let l = voice.layer;
            let volume = layer(l, L_VOLUME) * level * voice.gain;
            let pan = (region.pan + layer(l, L_PAN)).clamp(-1.0, 1.0);
            let gains = [volume * (1.0 - pan).min(1.0), volume * (1.0 + pan).min(1.0)];
            let mode = layer(l, L_FILTER) as usize;
            let filter = Filter::new(
                layer(l, L_CUTOFF),
                DAMPING_MAX - layer(l, L_RESONANCE) * DAMPING_RANGE,
                self.rate,
            );
            let base = sample.rate() / self.rate;
            let center = f64::from(region.keycenter);
            let cents = region.tune + layer(l, L_TUNE);
            let bend = bend + voice.expression.bend();
            let step_for = |pitch: f64| {
                base * ratio(((pitch + bend - center) * region.keytrack + cents) / CENTS)
            };
            let mut step = step_for(voice.pitch);
            for (out_left, out_right) in left.iter_mut().zip(right.iter_mut()) {
                if (voice.target - voice.pitch).abs() > GLIDE_DONE {
                    voice.pitch += (voice.target - voice.pitch) * glide_coef;
                    step = step_for(voice.pitch);
                } else {
                    voice.pitch = voice.target;
                }
                let env = voice.env.next();
                if !voice.env.active() {
                    voice.stop();
                    break;
                }
                let Some(mut frame) = voice.read(sample, region, step) else {
                    voice.stop();
                    break;
                };
                if mode > 0 {
                    for (value, state) in frame.iter_mut().zip(&mut voice.filters) {
                        *value = state.next(*value, filter, mode - 1);
                    }
                }
                *out_left += (frame[0] * env * gains[0]) as f32;
                *out_right += (frame[1] * env * gains[1]) as f32;
            }
        }
    }
}

impl Processor for Atlas {
    fn prepare(&mut self, setup: &ProcessSetup) {
        self.rate = f64::from(setup.sample_rate.max(1));
        self.fx.prepare(setup);
    }

    fn reset(&mut self) {
        self.voices = [Voice::default(); MAX_VOICES];
        self.held = [None; HELD_KEYS];
        self.round_robin = [0; KEYS];
        self.last_key = None;
        self.bend = 0.0;
        self.fx.reset();
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        segments::run(self, block);
        self.fx.process(block);
        for sample in block
            .outputs
            .iter_mut()
            .flat_map(|channel| channel.iter_mut())
        {
            *sample = output(f64::from(*sample));
        }
    }

    fn set_param(&mut self, id: ParamId, value: f64) {
        set(&SPECS, &mut self.params, id, value);
        let index = id.0 as usize;
        if let Some(&value) = self.params.get(index) {
            self.fx.set(index, value);
        }
        if index == POLYPHONY {
            let limit = (self.params[POLYPHONY] as usize).clamp(1, MAX_VOICES);
            for voice in &mut self.voices[limit..] {
                voice.note_off(true);
            }
        }
    }
}
