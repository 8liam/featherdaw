//! The Descant processor and its controller.
//!
//! A YIN detector follows the pitch of the mono sum. Each analysis finds the
//! lead's note in the key and scale, and from it the shift of every voice:
//! an interval above or below the lead, or the way to a held MIDI note. The
//! voices read the mono sum through tap shifters fitted to its period, so a sung
//! note crossfades in phase, and then through a formant stage that puts the
//! spectral envelope back or moves it. Two voices share each stereo stage.
//!
//! The lead stays stereo. With no correction it is only delayed; otherwise a
//! shifter of its own moves it part or all of the way to its note, and the
//! voices move with it, so the chord stays in tune with itself.
//!
//! The latency is half the shifter window plus the formant stage, whatever
//! the settings, so nothing jumps in time while a song plays.

use std::sync::Arc;

use super::chord::Chord;
use super::config::*;
use super::params::params;
use super::voice::{Voice, choice_index, level_gain, limit, ratio};
use crate::builtin::dsp::{
    DelayLine, FORMANT_FRAME_SECONDS, FormantWarp, NOTE_NAMES, PITCH_CLASSES, PitchCell,
    PitchDetector, REFERENCE_KEY, SEMITONES_PER_OCTAVE, ScaleMask, SmoothedParam, TapShifter,
    ms_to_frames, nearest_note, time_coef,
};
use crate::builtin::effect::{DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, VENDOR};
use crate::builtin::factory::apply_params;
use crate::builtin::pitch_corrector::params::{CUSTOM_SCALE, scale_mask};
use crate::config::{CHANNELS, HARMONY_VOICES};
use crate::error::PluginError;
use crate::param::ParamDescriptor;
use crate::processor::{EventKind, Processor, TransportInfo};
use crate::registry::{
    Controller, HarmonyReading, ProcessorFactory, ProcessorInfo, ProcessorInstance, ProcessorKind,
    Readout,
};
use crate::state::{ProcessorId, ProcessorState};

/// Voices one stereo formant stage carries.
const PAIR: usize = CHANNELS;
const PAIRS: usize = HARMONY_VOICES / PAIR;

/// Registry entry of Descant.
pub(in crate::builtin) fn factory() -> DescantFactory {
    DescantFactory {
        info: ProcessorInfo {
            id: ProcessorId::new(DESCANT_ID),
            name: NAME.to_string(),
            vendor: VENDOR.to_string(),
            kind: ProcessorKind::Effect,
        },
    }
}

/// Creates Descants whose processor and controller share the live pitches.
pub(in crate::builtin) struct DescantFactory {
    info: ProcessorInfo,
}

impl ProcessorFactory for DescantFactory {
    fn info(&self) -> &ProcessorInfo {
        &self.info
    }

    fn create(&self, state: &ProcessorState) -> Result<ProcessorInstance, PluginError> {
        let params = params();
        let pitches = Arc::new(Pitches::default());
        let mut processor: Box<dyn Processor> =
            Box::new(EffectProcessor::new(Descant::new(Arc::clone(&pitches))));
        apply_params(processor.as_mut(), &params, state);
        Ok(ProcessorInstance {
            processor,
            controller: Box::new(DescantController { params, pitches }),
        })
    }
}

/// The pitches the editor shows.
#[derive(Default)]
struct Pitches {
    lead: PitchCell,
    voices: [PitchCell; HARMONY_VOICES],
}

struct DescantController {
    params: Vec<ParamDescriptor>,
    pitches: Arc<Pitches>,
}

impl Controller for DescantController {
    fn params(&self) -> &[ParamDescriptor] {
        &self.params
    }

    fn readout(&self) -> Option<Readout> {
        Some(Readout::Harmony(HarmonyReading {
            lead: self.pitches.lead.load(),
            voices: self.pitches.voices.each_ref().map(PitchCell::load),
        }))
    }
}

struct Descant {
    rate: f64,
    midi: bool,
    key: usize,
    scale: usize,
    /// The notes the key and scale allow.
    mask: ScaleMask,
    reference: f64,
    correction: f64,
    glide_ms: f64,
    harmony_level: f64,

    detector: PitchDetector,
    /// Frames since the last analysis.
    since: usize,
    /// Pitch the last analysis heard, in MIDI keys.
    heard: Option<f64>,
    /// Analyses in a row without a pitch.
    misses: u32,
    /// The latest lead pitch and its slow average, in MIDI keys. Both stay
    /// through consonants and breaths.
    pitch: Option<f64>,
    slow: f64,
    /// The lead's note in the scale.
    note: Option<i32>,
    held: Chord,

    /// Mono sum of the input, which every voice reads.
    source: DelayLine,
    voices: [Voice; HARMONY_VOICES],
    formants: [FormantWarp; PAIRS],
    /// Whether each formant stage holds anything.
    running: [bool; PAIRS],

    lead_in: [DelayLine; CHANNELS],
    /// The shifted lead, waiting as long as the formant stage takes.
    lead_out: [DelayLine; CHANNELS],
    lead_taps: TapShifter,
    lead_target: f64,
    lead_shift: f64,
    /// Blend from the plain lead to the corrected one.
    corrected: SmoothedParam,
    lead_gain: SmoothedParam,

    /// Per-frame glide coefficient.
    glide: f64,
    /// Per-analysis coefficient of the slow pitch.
    settle: f64,
    pitches: Arc<Pitches>,
}

impl Descant {
    fn new(pitches: Arc<Pitches>) -> Self {
        let mut descant = Self {
            rate: DEFAULT_SAMPLE_RATE,
            midi: SOURCE_DEFAULT == SOURCE_MIDI,
            key: KEY_DEFAULT,
            scale: SCALE_DEFAULT,
            mask: [true; PITCH_CLASSES],
            reference: REFERENCE_DEFAULT,
            correction: CORRECTION_DEFAULT,
            glide_ms: GLIDE_DEFAULT,
            harmony_level: HARMONY_LEVEL_DEFAULT,
            detector: PitchDetector::default(),
            since: 0,
            heard: None,
            misses: 0,
            pitch: None,
            slow: 0.0,
            note: None,
            held: Chord::default(),
            source: DelayLine::default(),
            voices: VOICE_DEFAULTS.each_ref().map(Voice::new),
            formants: Default::default(),
            running: [false; PAIRS],
            lead_in: Default::default(),
            lead_out: Default::default(),
            lead_taps: TapShifter::default(),
            lead_target: 0.0,
            lead_shift: 0.0,
            corrected: SmoothedParam::new(0.0),
            lead_gain: SmoothedParam::new(level_gain(LEAD_LEVEL_DEFAULT)),
            glide: 0.0,
            settle: 0.0,
            pitches,
        };
        descant.update();
        descant
    }

    /// Recomputes what follows the parameters.
    fn update(&mut self) {
        self.glide = f64::from(time_coef(self.glide_ms, self.rate));
        self.settle = f64::from(time_coef(SLOW_PITCH_MS, self.rate / DETECT_HOP as f64));
        self.corrected
            .set(if self.correction > 0.0 { 1.0 } else { 0.0 });
        self.mask = scale_mask(self.key, self.scale, [false; PITCH_CLASSES]);
        let master = level_gain(self.harmony_level);
        for voice in &mut self.voices {
            voice.update_gains(master);
        }
        self.held.assign(self.enabled());
        self.retarget();
    }

    fn enabled(&self) -> [bool; HARMONY_VOICES] {
        self.voices.each_ref().map(|voice| voice.on)
    }

    fn formant_latency(&self) -> usize {
        self.formants[0].latency()
    }

    /// Fits every shifter to the lead's period, in frames.
    fn set_period(&mut self, period: Option<f64>) {
        self.lead_taps.set_period(period);
        for voice in &mut self.voices {
            voice.set_period(period);
        }
    }

    /// Takes in the detector's latest analysis.
    fn analysed(&mut self) {
        let Some(found) = self.detector.latest() else {
            self.heard = None;
            self.set_period(None);
            self.misses = self.misses.saturating_add(1);
            self.retarget();
            if self.misses == HOLD_ANALYSES {
                self.clear_pitches();
            }
            return;
        };
        self.misses = 0;
        let pitch =
            REFERENCE_KEY + SEMITONES_PER_OCTAVE * (found.frequency / self.reference).log2();
        self.slow = match self.pitch {
            Some(_) if (pitch - self.slow).abs() < VIBRATO_SPAN => {
                pitch + (self.slow - pitch) * self.settle
            }
            _ => pitch,
        };
        self.heard = Some(pitch);
        self.pitch = Some(pitch);
        self.set_period(Some(self.rate / found.frequency));
        self.retarget();
        self.publish(pitch, found.frequency);
    }

    /// Works out every shift from the lead, the settings and the held notes.
    fn retarget(&mut self) {
        let pitch = self.pitch;
        self.note = pitch.and_then(|pitch| nearest_note(&self.mask, pitch, self.note));
        // How far the lead is pulled. Consonants are not.
        let pull = match (self.heard, self.note) {
            (Some(pitch), Some(note)) => self.correction * (f64::from(note) - pitch),
            _ => 0.0,
        };
        self.lead_target = pull;
        let note = self
            .note
            .or_else(|| nearest_note(&self.mask, f64::from(FIRST_NOTE), None))
            .unwrap_or(FIRST_NOTE);
        for (index, voice) in self.voices.iter_mut().enumerate() {
            if !self.midi {
                voice.target = voice.interval(&self.mask, note) + pull;
                voice.sing(voice.on);
                continue;
            }
            // Aimed from the slow pitch the voice keeps the lead's vibrato;
            // correction takes it out.
            let key = self.held.voice(index);
            if let (Some(key), Some(pitch)) = (key, pitch) {
                let from = self.slow + self.correction * (pitch - self.slow);
                voice.target = key - from;
            }
            voice.sing(key.is_some() && pitch.is_some());
        }
    }

    /// Shows the lead at `pitch` and what each voice makes of it.
    fn publish(&self, pitch: f64, frequency: f64) {
        self.pitches.lead.store(frequency as f32, pitch as f32);
        for (cell, voice) in self.pitches.voices.iter().zip(&self.voices) {
            match voice.pitch(pitch) {
                Some(sung) => {
                    cell.store((frequency * ratio(sung - pitch)) as f32, sung as f32);
                }
                None => cell.clear(),
            }
        }
    }

    fn clear_pitches(&self) {
        self.pitches.lead.clear();
        for cell in &self.pitches.voices {
            cell.clear();
        }
    }

    /// Works out which formant stages run, and empties one that stops.
    fn wake(&mut self) {
        let after = self.formant_latency();
        for pair in 0..PAIRS {
            let mut active = false;
            for voice in &mut self.voices[pair * PAIR..(pair + 1) * PAIR] {
                active |= voice.active(after);
            }
            if self.running[pair] && !active {
                self.formants[pair].reset();
                for voice in &mut self.voices[pair * PAIR..(pair + 1) * PAIR] {
                    voice.reset();
                }
            }
            self.running[pair] = active;
        }
    }

    /// Renders frames up to the next analysis. Returns whether it is due.
    fn stretch(
        &mut self,
        [left_in, right_in]: [&[f32]; CHANNELS],
        [left_out, right_out]: [&mut [f32]; CHANNELS],
    ) -> bool {
        let frames = left_in.len();
        // An uncorrected lead reads one tap, so the blend starts clean.
        if self.corrected.current() == 0.0 && !self.corrected.is_ramping() {
            self.lead_taps.reset();
            self.lead_shift = 0.0;
        }
        self.wake();
        let mut due = false;
        for frame in 0..frames {
            let dry = [left_in[frame], right_in[frame]];
            let mono = 0.5 * (dry[0] + dry[1]);
            self.source.push(mono);
            due |= self.detector.push(mono);
            let mut out = self.lead(dry, frame);
            for pair in 0..PAIRS {
                if !self.running[pair] {
                    continue;
                }
                let voices = &mut self.voices[pair * PAIR..(pair + 1) * PAIR];
                let mut shifted = [0.0; PAIR];
                let mut warps = [1.0; PAIR];
                for (index, voice) in voices.iter_mut().enumerate() {
                    (shifted[index], warps[index]) = voice.shifted(&self.source, frame, self.glide);
                }
                let shaped = self.formants[pair].tick_each(shifted, warps);
                for (voice, sample) in voices.iter_mut().zip(shaped) {
                    let placed = voice.place(sample, frame);
                    out[0] += placed[0];
                    out[1] += placed[1];
                }
            }
            left_out[frame] = out[0];
            right_out[frame] = out[1];
        }
        for voice in &mut self.voices {
            voice.advance(frames);
        }
        self.corrected.advance(frames);
        self.lead_gain.advance(frames);
        due
    }

    /// The lead `latency` frames back, corrected as far as asked.
    #[inline]
    fn lead(&mut self, input: [f32; CHANNELS], frame: usize) -> [f32; CHANNELS] {
        self.lead_shift = self.lead_target + (self.lead_shift - self.lead_target) * self.glide;
        let wait = self.formant_latency() + 1;
        let aligned = self.lead_taps.half() + wait;
        let taps = self.lead_taps.taps();
        let corrected = self.corrected.peek(frame);
        let gain = self.lead_gain.peek(frame);
        let mut out = [0.0; CHANNELS];
        for (side, out) in out.iter_mut().enumerate() {
            self.lead_in[side].push(input[side]);
            self.lead_out[side].push(taps.read(&self.lead_in[side]));
            let plain = self.lead_in[side].read(aligned);
            let tuned = self.lead_out[side].read(wait);
            *out = (plain + (tuned - plain) * corrected) * gain;
        }
        let speed = self.lead_taps.speed(ratio(self.lead_shift));
        self.lead_taps.advance(speed);
        out
    }
}

impl Effect for Descant {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.rate = sample_rate;
        self.detector.allocate(sample_rate, DETECT_HOP);
        for formants in &mut self.formants {
            formants.allocate_adaptive(sample_rate, FORMANT_FRAME_SECONDS);
        }
        let window = ms_to_frames(SHIFT_WINDOW_MS, sample_rate);
        // A tap reads up to a window back.
        let reach = window + 4;
        let wait = self.formant_latency();
        self.source.allocate(reach);
        for (input, output) in self.lead_in.iter_mut().zip(&mut self.lead_out) {
            input.allocate(reach.max(window / 2 + wait + 4));
            output.allocate(wait + 4);
        }
        self.lead_taps.set_half(window / 2);
        let master = level_gain(self.harmony_level);
        for voice in &mut self.voices {
            voice.update_gains(master);
            voice.prepare(sample_rate, window / 2);
        }
        self.corrected.set_rate(sample_rate);
        self.lead_gain.set_rate(sample_rate);
        self.reset();
        self.corrected.snap();
        self.lead_gain.snap();
    }

    fn reset(&mut self) {
        self.detector.clear();
        self.since = 0;
        self.source.clear();
        for line in self.lead_in.iter_mut().chain(&mut self.lead_out) {
            line.clear();
        }
        for formants in &mut self.formants {
            formants.reset();
        }
        for voice in &mut self.voices {
            voice.reset();
        }
        self.running = [false; PAIRS];
        self.lead_taps.reset();
        self.lead_shift = 0.0;
        self.heard = None;
        self.set_period(None);
        self.misses = 0;
        self.pitch = None;
        self.note = None;
        self.held.clear();
        self.clear_pitches();
        self.update();
    }

    fn set_param(&mut self, id: u32, value: f64) {
        match id {
            SOURCE => {
                self.midi = choice_index(value, SOURCES.len()) == SOURCE_MIDI;
            }
            KEY => self.key = choice_index(value, NOTE_NAMES.len()),
            SCALE => self.scale = choice_index(value, CUSTOM_SCALE),
            REFERENCE => self.reference = limit(value, REFERENCE_RANGE),
            CORRECTION => {
                self.correction = limit(value, CORRECTION_RANGE);
            }
            GLIDE => self.glide_ms = limit(value, GLIDE_RANGE),
            LEAD_LEVEL => {
                let level = limit(value, LEVEL_RANGE);
                self.lead_gain.set(level_gain(level));
                return;
            }
            HARMONY_LEVEL => {
                self.harmony_level = limit(value, LEVEL_RANGE);
            }
            _ => {
                let Some(offset) = id.checked_sub(VOICE_BASE) else {
                    return;
                };
                let Some(voice) = self.voices.get_mut((offset / VOICE_STRIDE) as usize) else {
                    return;
                };
                voice.set_param(offset % VOICE_STRIDE, value);
            }
        }
        self.update();
    }

    fn note(&mut self, event: &EventKind) {
        match event {
            EventKind::NoteOn(note) => self.held.press(note, self.enabled()),
            EventKind::NoteOff(note) => self.held.release(note, self.enabled()),
            EventKind::AllNotesOff => self.held.clear(),
            _ => return,
        }
        self.retarget();
    }

    fn accepts_notes(&self) -> bool {
        true
    }

    fn render(
        &mut self,
        inputs: [&[f32]; CHANNELS],
        outputs: [&mut [f32]; CHANNELS],
        _transport: &TransportInfo,
    ) {
        let [left_in, right_in] = inputs;
        let [left_out, right_out] = outputs;
        let mut start = 0;
        // An analysis changes ramps, so a stretch ends where one is due.
        while start < left_in.len() {
            let end = left_in.len().min(start + DETECT_HOP - self.since);
            let due = self.stretch(
                [&left_in[start..end], &right_in[start..end]],
                [&mut left_out[start..end], &mut right_out[start..end]],
            );
            self.since += end - start;
            if due {
                self.since = 0;
                self.analysed();
            }
            start = end;
        }
    }

    fn latency(&self) -> u32 {
        (self.lead_taps.half() + self.formant_latency()) as u32
    }
}
