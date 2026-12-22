//! Two-operator FM with independent carrier and modulation envelopes.

mod layout;
#[cfg(test)]
mod tests;
pub(super) use layout::layout;
use std::f64::consts::TAU;
use std::marker::PhantomData;

use super::factory::BuiltinFactory;
use super::instrument::*;
use super::segments::{self, Segmented};
use crate::config::CHANNELS;
use crate::{EventKind, ParamId, ProcessBlock, ProcessSetup, Processor};

use crate::ParamUnit::{Milliseconds, None as Unitless, Percent};
use Scale::{Linear, Log, Steps};

pub const FM_ID: &str = "openstudio.fm";

const SPECS: [Param; 13] = [
    Param("Carrier Ratio", 1.0, 8.0, 1.0, Steps(Unitless)),
    Param("Modulator Ratio", 0.25, 16.0, 2.0, Log(Unitless)),
    Param("FM Depth", 0.0, 6.0, 1.35, Linear(Unitless)),
    Param("Mod Attack", 0.5, 5_000.0, 1.5, Log(Milliseconds)),
    Param("Mod Decay", 1.0, 5_000.0, 450.0, Log(Milliseconds)),
    Param("Mod Sustain", 0.0, 1.0, 0.19, Linear(Percent)),
    Param("Mod Release", 1.0, 10_000.0, 440.0, Log(Milliseconds)),
    Param("Amp Attack", 0.5, 5_000.0, 6.0, Log(Milliseconds)),
    Param("Amp Decay", 1.0, 5_000.0, 900.0, Log(Milliseconds)),
    Param("Amp Sustain", 0.0, 1.0, 0.42, Linear(Percent)),
    Param("Amp Release", 1.0, 10_000.0, 480.0, Log(Milliseconds)),
    Param("Velocity Brightness", 0.0, 1.0, 0.55, Linear(Percent)),
    Param("Level", 0.0, 1.0, 0.6, Linear(Percent)),
];

pub(super) fn factory() -> BuiltinFactory {
    BuiltinFactory {
        info: info(FM_ID, "FM Synth"),
        params: || descriptors(&SPECS),
        build: || Box::new(Fm::<Fast>::new()),
    }
}

#[derive(Default)]
struct Voice {
    carrier: f64,
    modulator: f64,
    modulation: Envelope,
}

/// The synth, with its sines from `M`.
struct Fm<M> {
    rate: f64,
    params: [f64; SPECS.len()],
    voices: Voices<Voice>,
    /// Pitch bend in semitones.
    bend: f64,
    maths: PhantomData<M>,
}

impl<M: Maths> Fm<M> {
    fn new() -> Self {
        Self {
            rate: DEFAULT_RATE,
            params: defaults(&SPECS),
            voices: Voices::default(),
            bend: 0.0,
            maths: PhantomData,
        }
    }
}

impl<M: Maths> Segmented for Fm<M> {
    fn event(&mut self, event: &EventKind) {
        match *event {
            EventKind::NoteOn(note) => self.voices.start(note, 16).data.modulation.trigger(),
            EventKind::NoteOff(note) => self.voices.release(Some(note)),
            EventKind::AllNotesOff => self.voices.release(None),
            EventKind::Param { id, value } => self.set_param(id, value),
            EventKind::NoteExpression(ref event) => self.voices.express(event),
            EventKind::PitchBend { value, .. } => self.bend = bend_semitones(value),
        }
    }

    fn render(&mut self, _inputs: [&[f32]; CHANNELS], [left, right]: [&mut [f32]; CHANNELS]) {
        let [
            carrier_ratio,
            mod_ratio,
            depth,
            ma,
            md,
            ms,
            mr,
            aa,
            ad,
            as_,
            ar,
            sensitivity,
            gain,
        ] = self.params;
        let amp = Adsr::new([aa, ad, as_, ar], self.rate);
        let mod_env = Adsr::new([ma, md, ms, mr], self.rate);
        left.fill(0.0);
        for slot in &mut self.voices.slots {
            let Some(note) = slot.note else { continue };
            let velocity = f64::from(note.velocity.clamp(0.0, 1.0));
            let base = hz(note.pitch() + self.bend + slot.expression.bend()) / self.rate;
            let carrier_step = (base * carrier_ratio).min(0.45);
            let mod_step = (base * mod_ratio).min(0.45);
            // Fade the modulation at high pitches as its sidebands approach Nyquist.
            let bandwidth = ((0.45 - carrier_step) / mod_step - 1.0).max(0.0);
            // Timbre opens the modulation as it would a filter.
            let depth = depth * ratio(slot.expression.brightness());
            let index = depth.min(bandwidth) * (1.0 - sensitivity * (1.0 - velocity));
            let voice = &mut slot.data;
            if slot.amp.released() {
                voice.modulation.release();
            }
            for left in left.iter_mut() {
                if !slot.amp.active() {
                    break;
                }
                let offset =
                    M::sine(voice.modulator) * voice.modulation.next(mod_env) * index / TAU;
                let level = slot.amp.next(amp) * velocity * gain * slot.expression.next_gain();
                *left += (M::sine(voice.carrier + offset) * level) as f32;
                voice.carrier = (voice.carrier + carrier_step).fract();
                voice.modulator = (voice.modulator + mod_step).fract();
            }
        }
        for (left, right) in left.iter_mut().zip(right) {
            *left = output(f64::from(*left));
            *right = *left;
        }
    }
}

impl<M: Maths> Processor for Fm<M> {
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
