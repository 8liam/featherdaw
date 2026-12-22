//! One Filament voice: where it is in the source, its envelopes and LFOs,
//! and the partials of its next synthesis frame. A frame is worked out every
//! hop from the voice's own start, so notes begin on their exact sample.

use std::f64::consts::{FRAC_PI_4, SQRT_2};

use super::config::*;
use super::map::{GRID, PartialMap, grid_position, read_grid};
use super::maths::{exp2, wrap};
use super::patch::{FramePatch, LfoPatch, Patch};
use super::spectrum::{Partials, Synth};
use crate::NoteEvent;
use crate::builtin::instrument::{Envelope, Noise, VoiceExpression};
use crate::config::CHANNELS;

/// Working lists shared by every voice, one entry per partial.
pub(super) struct Lists {
    pitch: Vec<f32>,
    amp: Vec<f32>,
    /// The partials that sound: their slots, steps, levels and phases.
    slots: Vec<usize>,
    step: Vec<f32>,
    level: Vec<f32>,
    phase: Vec<f32>,
    /// Cycles each moves in a hop, and its step in one unison copy.
    moved: Vec<f32>,
    tuned: Vec<f32>,
}

impl Lists {
    pub(super) fn new() -> Self {
        let list = || vec![0.0; MAX_PARTIALS];
        Self {
            pitch: list(),
            amp: list(),
            slots: vec![0; MAX_PARTIALS],
            step: list(),
            level: list(),
            phase: list(),
            moved: list(),
            tuned: list(),
        }
    }
}

/// The buffers a voice keeps from one frame to the next.
struct Buffers {
    /// Phase of every partial of every unison copy, in cycles.
    phase: Vec<f32>,
    /// Step of each partial at the last frame, in cycles per sample.
    step: Vec<f32>,
    /// Pitch each slot last sounded at, for levels that outlive it.
    pitch: Vec<f32>,
    /// Smeared level of each partial and noise band.
    level: Vec<f32>,
    bands: [f32; GRID],
    ready: [Vec<f32>; CHANNELS],
    overlap: [Vec<f32>; CHANNELS],
}

/// Values that change with every note.
#[derive(Clone, Copy, Default)]
struct Playing {
    velocity: f64,
    random: f64,
    env2: Envelope,
    env2_level: f64,
    lfo_phase: [f64; LFOS],
    lfo_held: [f64; LFOS],
    /// Seconds of the source played past the scan position.
    travel: f64,
    ripple: f64,
    /// Octaves left to glide, and their change per hop.
    glide: f64,
    glide_step: f64,
    noise_frame: usize,
}

pub(super) struct Voice {
    pub note: Option<NoteEvent>,
    pub amp: Envelope,
    pub age: u64,
    /// The note's own bend, pressure and timbre.
    pub expression: VoiceExpression,
    playing: Playing,
    /// Frames of `ready` already played. The hop once it is used up.
    cursor: usize,
    buffers: Buffers,
}

/// What a voice reads besides its patch.
pub(super) struct Surroundings<'a> {
    pub patch: &'a Patch,
    pub map: &'a PartialMap,
    /// Pitch bend of the note's channel, in semitones.
    pub bend: f64,
}

/// How a note starts.
pub(super) struct Start {
    pub note: NoteEvent,
    pub age: u64,
    /// Octaves from the new key to the last one, and the frames to cross them.
    pub glide: (f64, f64),
    /// Phases of the LFOs that run on through notes.
    pub free_lfo: [f64; LFOS],
}

fn shaped(lfo: &LfoPatch, phase: f64, held: f64) -> f64 {
    match lfo.shape {
        LFO_SINE => (phase * std::f64::consts::TAU).sin(),
        LFO_TRIANGLE => 1.0 - 4.0 * ((phase + 0.25).fract() - 0.5).abs(),
        LFO_SAW => 2.0 * phase - 1.0,
        LFO_SQUARE => {
            if phase < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        _ => held,
    }
}

impl Voice {
    pub(super) fn new(hop: usize) -> Self {
        let buffer = || [vec![0.0; hop], vec![0.0; hop]];
        Self {
            note: None,
            amp: Envelope::default(),
            age: 0,
            expression: VoiceExpression::default(),
            playing: Playing::default(),
            cursor: hop,
            buffers: Buffers {
                phase: vec![0.0; MAX_PARTIALS * MAX_UNISON],
                step: vec![0.0; MAX_PARTIALS],
                pitch: vec![0.0; MAX_PARTIALS],
                level: vec![0.0; MAX_PARTIALS],
                bands: [0.0; GRID],
                ready: buffer(),
                overlap: buffer(),
            },
        }
    }

    pub(super) fn start(
        &mut self,
        around: &Surroundings<'_>,
        start: Start,
        noise: &mut Noise,
        synth: &mut Synth,
        lists: &mut Lists,
    ) {
        let patch = around.patch;
        self.note = Some(start.note);
        self.age = start.age;
        self.expression = VoiceExpression::default();
        self.amp = Envelope::default();
        self.amp.trigger();
        let mut env2 = Envelope::default();
        env2.trigger();
        let hop = synth.hop();
        let (glide, frames) = start.glide;
        self.playing = Playing {
            velocity: f64::from(start.note.velocity.clamp(0.0, 1.0)),
            random: noise.next(),
            env2,
            lfo_phase: std::array::from_fn(|index| {
                if patch.lfos[index].retrigger {
                    0.0
                } else {
                    start.free_lfo[index]
                }
            }),
            lfo_held: std::array::from_fn(|_| noise.next()),
            glide: if frames > 0.0 { glide } else { 0.0 },
            glide_step: glide * hop as f64 / frames.max(1.0),
            noise_frame: ((noise.next() * 0.5 + 0.5) * synth.noise_count() as f64) as usize,
            ..Playing::default()
        };
        // The first copy keeps its partials near a sine start; the others
        // are scattered, or they would all begin as one loud copy.
        for (index, phase) in self.buffers.phase.iter_mut().enumerate() {
            let spread = if index < MAX_PARTIALS {
                patch.phase_random
            } else {
                1.0
            };
            *phase = (0.5 * noise.next() * spread) as f32 - 0.25;
        }
        for overlap in &mut self.buffers.overlap {
            overlap.fill(0.0);
        }
        self.cursor = 0;
        // The frame centred on the first sample, then the one a hop later:
        // between them they make the first hop.
        self.frame(around, true, synth, lists);
        self.advance(patch, hop, noise);
        self.frame(around, false, synth, lists);
    }

    /// Adds the voice to the outputs.
    pub(super) fn render(
        &mut self,
        around: &Surroundings<'_>,
        noise: &mut Noise,
        synth: &mut Synth,
        lists: &mut Lists,
        [left, right]: [&mut [f32]; CHANNELS],
    ) {
        let patch = around.patch;
        let hop = synth.hop();
        let level = 1.0 - patch.velocity * (1.0 - self.playing.velocity);
        let mut done = 0;
        while done < left.len() {
            if self.cursor == hop {
                self.advance(patch, hop, noise);
                self.frame(around, false, synth, lists);
                self.cursor = 0;
            }
            let count = (hop - self.cursor).min(left.len() - done);
            let [ready_left, ready_right] = &self.buffers.ready;
            let ready = self.cursor..self.cursor + count;
            let source = ready_left[ready.clone()].iter().zip(&ready_right[ready]);
            let out = left[done..done + count]
                .iter_mut()
                .zip(&mut right[done..done + count]);
            for ((left, right), (from_left, from_right)) in out.zip(source) {
                let gain = self.amp.next(patch.amp) * level * self.expression.next_gain();
                let gain = gain as f32 * VOICE_GAIN;
                *left += from_left * gain;
                *right += from_right * gain;
            }
            self.cursor += count;
            done += count;
            if !self.amp.active() {
                self.note = None;
                return;
            }
        }
    }

    /// Moves the envelopes, LFOs, scan and glide on by a hop.
    fn advance(&mut self, patch: &Patch, hop: usize, noise: &mut Noise) {
        let playing = &mut self.playing;
        if self.amp.released() {
            playing.env2.release();
        }
        for _ in 0..hop {
            playing.env2_level = playing.env2.next(patch.env2);
        }
        for (index, lfo) in patch.lfos.iter().enumerate() {
            let next = playing.lfo_phase[index] + lfo.step * hop as f64;
            if next >= 1.0 {
                playing.lfo_held[index] = noise.next();
            }
            playing.lfo_phase[index] = next.fract();
        }
        let seconds = hop as f64 / patch.rate;
        playing.travel += patch.speed * seconds;
        playing.ripple = (playing.ripple + patch.ripple_rate * seconds).rem_euclid(1.0);
        playing.glide = if playing.glide.abs() <= playing.glide_step.abs() {
            0.0
        } else {
            playing.glide - playing.glide_step
        };
        playing.noise_frame += 1;
    }

    /// The sum the matrix sends to each destination.
    fn modulation(&self, patch: &Patch, key: f64) -> [f64; DESTINATIONS] {
        let playing = &self.playing;
        let lfo = |index: usize| {
            shaped(
                &patch.lfos[index],
                playing.lfo_phase[index],
                playing.lfo_held[index],
            )
        };
        // In the order of `MOD_SOURCES`.
        let sources = [
            0.0,
            playing.env2_level,
            lfo(0),
            lfo(1),
            playing.velocity,
            ((key - KEY_PIVOT) / KEY_SPAN).clamp(-1.0, 1.0),
            playing.random,
        ];
        let mut sums = [0.0; DESTINATIONS];
        for route in &patch.routes {
            if let (Some(sum), Some(source)) = (sums.get_mut(route.dest), sources.get(route.source))
            {
                *sum += source * route.amount;
            }
        }
        sums
    }

    /// Where the source is read, 0 to 1.
    fn position(&self, patch: &Patch, map: &PartialMap, shift: f64) -> f64 {
        let at = (patch.scan + shift).clamp(0.0, 1.0) + self.playing.travel / map.seconds;
        match patch.scan_mode {
            SCAN_ONCE => at.clamp(0.0, 1.0),
            SCAN_PING_PONG => 1.0 - (at.rem_euclid(2.0) - 1.0).abs(),
            // The very end still plays the end, not the start.
            _ if (0.0..=1.0).contains(&at) => at,
            _ => at.rem_euclid(1.0),
        }
    }

    /// Works out the spectrum for the voice's present, and finishes a hop.
    fn frame(
        &mut self,
        around: &Surroundings<'_>,
        first: bool,
        synth: &mut Synth,
        lists: &mut Lists,
    ) {
        let Surroundings { patch, map, bend } = *around;
        let Some(note) = self.note else {
            return;
        };
        let key = note.pitch();
        let mods = self.modulation(patch, key);
        let octaves = |semitones: f64| semitones / SEMITONES;
        let pitch = octaves(
            key - 69.0 + bend + self.expression.bend() + mods[DEST_PITCH] * MOD_PITCH_SEMITONES,
        ) + patch.transpose
            + self.playing.glide
            + 440.0_f64.log2();
        let track = patch.key_track * octaves(key - KEY_PIVOT);
        let cutoff = patch.cutoff
            + track
            + patch.filter_env * self.playing.env2_level
            + octaves(mods[DEST_CUTOFF] * MOD_CUTOFF_SEMITONES + self.expression.brightness());
        let noise = (patch.noise + mods[DEST_NOISE]).clamp(-1.0, 1.0) as f32;
        let blur = patch.blur_ms + mods[DEST_BLUR] * MOD_BLUR_MS;
        let hop = synth.hop();
        let settings = FramePatch {
            patch,
            position: self.position(patch, map, mods[DEST_SCAN]) as f32,
            base: (pitch + patch.root.map_or(0.0, |root| f64::from(map.root) - root)) as f32,
            formant_shift: (patch.formant_shift + octaves(mods[DEST_FORMANT] * MOD_PITCH_SEMITONES))
                as f32,
            stretch: (1.0 + MAX_STRETCH * (patch.stretch + mods[DEST_STRETCH]).clamp(-1.0, 1.0))
                as f32,
            balance: [(1.0 - noise).min(1.0), (1.0 + noise).min(1.0)],
            follow_levels: if first || blur <= 0.0 {
                1.0
            } else {
                (1.0 - (-(hop as f64) / (blur * 0.001 * patch.rate)).exp()) as f32
            },
            cutoff: cutoff as f32,
            shape_amount: (patch.shape_amount + mods[DEST_SHAPE]).clamp(0.0, 1.0) as f32,
            ripple_depth: (patch.ripple_depth + mods[DEST_RIPPLE_DEPTH]).clamp(0.0, 1.0) as f32,
            ripple_phase: (patch.ripple_offset + self.playing.ripple + mods[DEST_RIPPLE_OFFSET])
                as f32,
        };
        let detune = (patch.detune + mods[DEST_DETUNE] * MOD_DETUNE_CENTS).max(0.0);
        let amp = (1.0 + mods[DEST_AMP]).max(0.0);
        let pan = patch.pan + mods[DEST_PAN];

        synth.clear();
        let count = self.partials(&settings, map, first, lists);
        self.copies(patch, count, first, [detune, amp, pan], synth, lists);
        if map.noisy {
            for (channel, gain) in place(pan, amp).into_iter().enumerate() {
                let bands = self.buffers.bands.map(|band| band * gain);
                // Half the loop apart, the channels have nothing in common.
                let frame = self.playing.noise_frame + channel * synth.noise_count() / CHANNELS;
                synth.add_noise(channel, frame, &bands);
            }
        }
        for (channel, (ready, overlap)) in self
            .buffers
            .ready
            .iter_mut()
            .zip(&mut self.buffers.overlap)
            .enumerate()
        {
            synth.finish(channel, ready, overlap);
        }
    }

    /// Reads the source and runs the spectral tools, leaving the partials
    /// that sound at the front of `lists`. Returns how many.
    fn partials(
        &mut self,
        settings: &FramePatch<'_>,
        map: &PartialMap,
        first: bool,
        lists: &mut Lists,
    ) -> usize {
        let patch = settings.patch;
        let slots = map.slots;
        let (pitch, amp) = (&mut lists.pitch[..slots], &mut lists.amp[..slots]);
        let reading = map.read(settings.position, pitch, amp);
        let held = &mut self.buffers.pitch[..slots];
        for ((pitch, amp), held) in pitch.iter_mut().zip(amp.iter()).zip(held) {
            // A silent slot has no pitch of its own: what still rings there
            // keeps the last one.
            *held = if first || *amp > 0.0 { *pitch } else { *held };
            *pitch = *held;
        }
        let base = settings.base + reading.drift * patch.follow;
        let limit = patch.harmonics + 1e-3;
        let formants = patch.formant_keep > 0.0 || settings.formant_shift != 0.0;
        let shaped = patch.shaped() && settings.shape_amount > 0.0;
        let rippled = settings.ripple_depth > 0.0;
        let rate = -(patch.rate.log2() as f32);
        for (pitch, amp) in pitch.iter_mut().zip(amp.iter_mut()) {
            let harmonic = *pitch - reading.drift;
            let moved = harmonic * settings.stretch;
            let hz = base + moved;
            if *amp > 0.0 {
                let mut lift = 0.0;
                if formants {
                    let from = *pitch + map.root;
                    let to = from + (hz - from) * patch.formant_keep - settings.formant_shift;
                    let level = |hz: f32| read_grid(&reading.envelope, grid_position(hz));
                    lift += (level(to) - level(from)).clamp(FORMANT_CUT, FORMANT_LIFT);
                }
                if shaped {
                    lift += settings.shape(moved);
                }
                let mut gain = settings.balance[0] * settings.filter(hz - settings.cutoff);
                if rippled {
                    gain *= settings.ripple(moved);
                }
                if harmonic > limit {
                    gain = 0.0;
                }
                *amp *= gain * exp2(lift);
            }
            *pitch = hz + rate;
        }
        for pitch in pitch.iter_mut() {
            *pitch = exp2(*pitch);
        }
        let share = settings.follow_levels;
        let mut count = 0;
        for (slot, ((step, amp), level)) in pitch
            .iter()
            .zip(amp.iter())
            .zip(&mut self.buffers.level)
            .enumerate()
        {
            *level += (amp - *level) * share;
            if *level < FLUSH {
                *level = 0.0;
            }
            if *level > SILENT && *step < MAX_STEP {
                lists.slots[count] = slot;
                lists.step[count] = *step;
                lists.level[count] = *level;
                count += 1;
            }
        }
        if map.noisy {
            // Noise moves with the key as the partials' formants do.
            let shift = settings.formant_shift
                + (base - map.root - reading.drift) * (1.0 - patch.formant_keep);
            let bands = settings.noise_bands(&reading.noise, shift);
            for (level, band) in self.buffers.bands.iter_mut().zip(bands) {
                *level += (band - *level) * share;
                if *level < FLUSH {
                    *level = 0.0;
                }
            }
        }
        count
    }

    /// Turns the phases of every unison copy and adds it to the spectrum.
    fn copies(
        &mut self,
        patch: &Patch,
        count: usize,
        first: bool,
        [detune, amp, pan]: [f64; 3],
        synth: &mut Synth,
        lists: &mut Lists,
    ) {
        let hop = synth.hop() as f32;
        let last = patch.unison.saturating_sub(1).max(1) as f64;
        let level = amp / (patch.unison as f64).sqrt();
        let step = &lists.step[..count];
        let slots = &lists.slots[..count];
        // Cycles since the last frame, at the average of its step and this
        // one. A partial that was silent starts at its own step.
        for ((moved, step), &slot) in lists.moved.iter_mut().zip(step).zip(slots) {
            let before = self.buffers.step[slot];
            let from = if before > 0.0 { before } else { *step };
            *moved = 0.5 * (from + step) * hop;
        }
        self.buffers.step.fill(0.0);
        for (step, &slot) in step.iter().zip(slots) {
            self.buffers.step[slot] = *step;
        }
        for (copy, phases) in self
            .buffers
            .phase
            .as_chunks_mut::<MAX_PARTIALS>()
            .0
            .iter_mut()
            .take(patch.unison)
            .enumerate()
        {
            let side = if patch.unison > 1 {
                2.0 * copy as f64 / last - 1.0
            } else {
                0.0
            };
            let ratio = (0.5 * side * detune / 1_200.0).exp2() as f32;
            let moved = lists.moved[..count].iter();
            for ((&slot, moved), phase) in slots.iter().zip(moved).zip(&mut lists.phase) {
                if !first {
                    phases[slot] = wrap(phases[slot] + wrap(moved * ratio));
                }
                *phase = phases[slot];
            }
            let gains = place(pan + side * patch.spread, level);
            for (tuned, step) in lists.tuned.iter_mut().zip(step) {
                *tuned = (step * ratio).min(MAX_STEP);
            }
            synth.add(
                &Partials {
                    step: &lists.tuned[..count],
                    amp: &lists.level[..count],
                    phase: &lists.phase[..count],
                },
                gains,
            );
        }
    }
}

/// Equal-power gains of a -1 to 1 pan, 1 in the middle.
fn place(pan: f64, level: f64) -> [f32; CHANNELS] {
    let angle = (pan.clamp(-1.0, 1.0) + 1.0) * FRAC_PI_4;
    [angle.cos(), angle.sin()].map(|gain| (gain * SQRT_2 * level) as f32)
}
