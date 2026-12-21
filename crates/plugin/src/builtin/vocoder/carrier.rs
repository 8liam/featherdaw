//! The carrier oscillators: one band-limited saw, pulse or supersaw, and
//! the polyphonic pool that plays the notes routed to the vocoder in MIDI
//! mode. Voices live in a fixed array, so no note allocates.

use super::config::{
    A4_HZ, A4_NOTE, BEND_SEMITONES, CENTS_PER_SEMITONE, MIDI_VOICES, SEMITONES_PER_OCTAVE,
    SUPERSAW_CENTS, SUPERSAW_PHASES, SUPERSAW_SAWS, SUPERSAW_SPREAD, VOICE_SILENT,
};
use crate::builtin::dsp::flush_denormal;
use crate::processor::{NoteEvent, NoteGlide};

/// The pitched wave an oscillator plays.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Wave {
    Saw,
    Pulse,
    Supersaw,
}

/// Frequency ratio of each supersaw saw for `detune` (0 to 1).
pub(super) fn spread(detune: f64) -> [f64; SUPERSAW_SAWS] {
    SUPERSAW_SPREAD.map(|share| {
        (share * detune * SUPERSAW_CENTS / CENTS_PER_SEMITONE / SEMITONES_PER_OCTAVE).exp2()
    })
}

/// Frequency of `pitch` in fractional MIDI keys.
fn hertz(pitch: f64) -> f64 {
    A4_HZ * ((pitch - A4_NOTE) / SEMITONES_PER_OCTAVE).exp2()
}

/// The polyBLEP correction for a step at phase 0, `dt` per frame.
#[inline]
fn blep(phase: f64, dt: f64) -> f64 {
    if phase < dt {
        let t = phase / dt;
        2.0 * t - t * t - 1.0
    } else if phase > 1.0 - dt {
        let t = (phase - 1.0) / dt;
        t * t + 2.0 * t + 1.0
    } else {
        0.0
    }
}

#[inline]
fn saw(phase: f64, dt: f64) -> f64 {
    2.0 * phase - 1.0 - blep(phase, dt)
}

/// One oscillator. Saw and pulse use the first phase; the supersaw all.
#[derive(Clone, Copy)]
pub(super) struct Osc {
    phases: [f64; SUPERSAW_SAWS],
    /// Cycles per frame of the centre saw.
    step: f64,
}

impl Default for Osc {
    fn default() -> Self {
        Self {
            phases: SUPERSAW_PHASES,
            step: 0.0,
        }
    }
}

impl Osc {
    /// Plays `hz` at `rate`, at most at Nyquist.
    pub(super) fn tune(&mut self, hz: f64, rate: f64) {
        self.step = (hz / rate).min(0.5);
    }

    /// Back to the start phases.
    pub(super) fn restart(&mut self) {
        self.phases = SUPERSAW_PHASES;
    }

    #[inline]
    pub(super) fn next(&mut self, wave: Wave, ratios: &[f64; SUPERSAW_SAWS]) -> f64 {
        let dt = self.step;
        match wave {
            Wave::Saw | Wave::Pulse => {
                let phase = self.phases[0];
                let value = if wave == Wave::Pulse {
                    let square = if phase < 0.5 { 1.0 } else { -1.0 };
                    square + blep(phase, dt) - blep((phase + 0.5).fract(), dt)
                } else {
                    saw(phase, dt)
                };
                self.phases[0] = (phase + dt).fract();
                value
            }
            Wave::Supersaw => {
                let mut sum = 0.0;
                for (phase, ratio) in self.phases.iter_mut().zip(ratios) {
                    let dt = (dt * ratio).min(0.5);
                    sum += saw(*phase, dt);
                    *phase = (*phase + dt).fract();
                }
                // Unrelated saws add by power: this keeps one saw's level.
                sum / (SUPERSAW_SAWS as f64).sqrt()
            }
        }
    }
}

/// One MIDI voice.
#[derive(Clone, Copy, Default)]
struct Voice {
    osc: Osc,
    /// The key holding the voice, or `None` once released.
    key: Option<u8>,
    /// Semitones above the key, from the chord setting.
    offset: f64,
    /// Pitch now and the pitch it glides to, in fractional MIDI keys.
    pitch: f64,
    target: f64,
    /// Keys per frame while gliding, and frames of glide left.
    glide_step: f64,
    glide_left: u32,
    /// Envelope level, 0 when the voice is free.
    level: f32,
    /// When the voice started, for stealing and slides.
    age: u64,
}

impl Voice {
    fn free(&self) -> bool {
        self.key.is_none() && self.level == 0.0
    }

    fn glide_to(&mut self, target: f64, frames: u32) {
        self.target = target;
        if frames == 0 {
            self.pitch = target;
            self.glide_left = 0;
        } else {
            self.glide_step = (target - self.pitch) / f64::from(frames);
            self.glide_left = frames;
        }
    }
}

/// Envelope and glide settings of the pool.
pub(super) struct PoolTiming {
    pub(super) rate: f64,
    pub(super) attack_coef: f32,
    pub(super) release_coef: f32,
    /// Glide from the last note to a new one, in frames; 0 is off.
    pub(super) glide_frames: u32,
}

/// The voices that play the notes routed to the vocoder.
pub(super) struct NotePool {
    voices: [Voice; MIDI_VOICES],
    clock: u64,
    /// Pitch of the newest note on, where a glide starts.
    last: Option<f64>,
    /// Pitch bend in semitones.
    bend: f64,
}

impl NotePool {
    pub(super) fn new() -> Self {
        Self {
            voices: [Voice::default(); MIDI_VOICES],
            clock: 0,
            last: None,
            bend: 0.0,
        }
    }

    /// Silences every voice at once and forgets the last note.
    pub(super) fn clear(&mut self) {
        self.voices = [Voice::default(); MIDI_VOICES];
        self.last = None;
        self.bend = 0.0;
    }

    /// Releases every voice.
    pub(super) fn release_all(&mut self) {
        for voice in &mut self.voices {
            voice.key = None;
        }
    }

    pub(super) fn release(&mut self, key: u8) {
        for voice in &mut self.voices {
            if voice.key == Some(key) {
                voice.key = None;
            }
        }
    }

    /// Bends every voice, `value` from -1 to 1.
    pub(super) fn bend(&mut self, value: f32) {
        self.bend = f64::from(value.clamp(-1.0, 1.0)) * BEND_SEMITONES;
    }

    /// Starts `note`, one voice per chord `offsets`.
    pub(super) fn press(&mut self, note: &NoteEvent, offsets: &[f64], timing: &PoolTiming) {
        let base = note.pitch();
        if let NoteGlide::Slide { frames } = note.glide
            && self.slide(base, frames)
        {
            self.last = Some(base);
            return;
        }
        let age = self.clock;
        self.clock += 1;
        for &offset in offsets {
            let index = self.pick(note.key, offset);
            let voice = &mut self.voices[index];
            let target = base + offset;
            let (start, frames) = match (note.glide, self.last) {
                (NoteGlide::Portamento { from, frames }, _) => (f64::from(from) + offset, frames),
                (_, Some(last)) if timing.glide_frames > 0 => (last + offset, timing.glide_frames),
                _ => (target, 0),
            };
            if voice.free() {
                voice.osc.restart();
            }
            voice.key = Some(note.key);
            voice.offset = offset;
            voice.age = age;
            voice.pitch = start;
            voice.glide_to(target, frames);
            voice.osc.tune(hertz(voice.pitch + self.bend), timing.rate);
        }
        self.last = Some(base);
    }

    /// Bends the newest held note's voices to `base`. False when nothing is
    /// held.
    fn slide(&mut self, base: f64, frames: u32) -> bool {
        let Some(newest) = self
            .voices
            .iter()
            .filter(|voice| voice.key.is_some())
            .map(|voice| voice.age)
            .max()
        else {
            return false;
        };
        for voice in &mut self.voices {
            if voice.key.is_some() && voice.age == newest {
                let target = base + voice.offset;
                voice.glide_to(target, frames);
            }
        }
        true
    }

    /// The voice for `key` at `offset`: the one it already holds, a free
    /// one, the quietest released one, or else the oldest.
    fn pick(&self, key: u8, offset: f64) -> usize {
        let find = |test: &dyn Fn(&Voice) -> bool| self.voices.iter().position(test);
        if let Some(index) = find(&|voice| voice.key == Some(key) && voice.offset == offset) {
            return index;
        }
        if let Some(index) = find(&Voice::free) {
            return index;
        }
        let released = self
            .voices
            .iter()
            .enumerate()
            .filter(|(_, voice)| voice.key.is_none())
            .min_by(|a, b| a.1.level.total_cmp(&b.1.level))
            .map(|(index, _)| index);
        released.unwrap_or_else(|| {
            self.voices
                .iter()
                .enumerate()
                .min_by_key(|(_, voice)| voice.age)
                .map_or(0, |(index, _)| index)
        })
    }

    /// Retunes every voice, after a rate or bend change.
    pub(super) fn retune(&mut self, rate: f64) {
        for voice in &mut self.voices {
            voice.osc.tune(hertz(voice.pitch + self.bend), rate);
        }
    }

    /// The next frame of every sounding voice, and how open the voices are
    /// together (0 to 1), for gating noise.
    #[inline]
    pub(super) fn next(
        &mut self,
        wave: Wave,
        ratios: &[f64; SUPERSAW_SAWS],
        timing: &PoolTiming,
    ) -> (f64, f32) {
        let mut sum = 0.0;
        let mut open = 0.0;
        for voice in &mut self.voices {
            if voice.free() {
                continue;
            }
            let (goal, coef) = match voice.key {
                Some(_) => (1.0, timing.attack_coef),
                None => (0.0, timing.release_coef),
            };
            voice.level = flush_denormal(goal + coef * (voice.level - goal));
            if voice.key.is_none() && voice.level < VOICE_SILENT {
                voice.level = 0.0;
                continue;
            }
            if voice.glide_left > 0 {
                voice.glide_left -= 1;
                voice.pitch = if voice.glide_left == 0 {
                    voice.target
                } else {
                    voice.pitch + voice.glide_step
                };
                voice.osc.tune(hertz(voice.pitch + self.bend), timing.rate);
            }
            sum += voice.osc.next(wave, ratios) * f64::from(voice.level);
            open += voice.level;
        }
        // Held notes add by power, like a chord on a synth.
        (sum / f64::from(open.max(1.0)).sqrt(), open.min(1.0))
    }
}
