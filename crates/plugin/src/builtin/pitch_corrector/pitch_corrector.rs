//! The pitch corrector processor and its controller.
//!
//! A YIN detector follows the pitch of the mono sum, inside the chosen
//! voice range. Each analysis picks the nearest note the key and scale (or
//! the custom note switches) allow, with a little hysteresis, and sets the
//! shift that lands on it. Humanize keeps part of the input's own movement
//! around a slow average, so vibrato survives. The shift glides to its
//! target over the speed time and drives a delay-line shifter. With formants
//! kept, a formant warp undoes the envelope move the shift causes.
//! Unpitched input relaxes the shift back to zero.
//!
//! In MIDI target mode the newest held note (from a channel whose notes are
//! routed to this mixer track) is the target instead of the scale. Note
//! events arrive between rendered slices on their own frame and retarget at
//! once. With no note held it falls back to the scale or passes the input
//! through. Held notes live in a fixed array, so no event allocates.
//!
//! Low latency mode swaps in a short shifter window, a short formant frame
//! and a faster analysis hop, for monitoring a live voice. Both sets are
//! allocated in `prepare`, so the switch never allocates.
//!
//! Each analysis stores what it heard and where it pulls it in two atomics
//! the controller shares, so the editor reads them without locks.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use super::config::*;
use crate::builtin::dsp::{
    CENTS_PER_SEMITONE, DelayLine, FormantWarp, MS_PER_SECOND, NOTE_NAMES, PitchDetector,
    REFERENCE_KEY, SEMITONES_PER_OCTAVE, SmoothedParam, TapShifter, ms_to_frames,
};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, VENDOR, is_on, ms_linear_param, percent_param,
    toggle_param,
};
use crate::builtin::factory::apply_params;
use crate::config::CHANNELS;
use crate::error::PluginError;
use crate::param::{ParamCurve, ParamDescriptor, ParamUnit};
use crate::processor::{EventKind, Processor, TransportInfo};
use crate::registry::{
    Controller, CorrectionReading, PitchReading, ProcessorFactory, ProcessorInfo,
    ProcessorInstance, ProcessorKind, Readout,
};
use crate::state::{ProcessorId, ProcessorState};

/// Pitch classes in an octave.
const PITCH_CLASSES: usize = 12;

/// Registry entry of the pitch corrector.
pub(in crate::builtin) fn factory() -> CorrectorFactory {
    CorrectorFactory {
        info: ProcessorInfo {
            id: ProcessorId::new(PITCH_CORRECTOR_ID),
            name: NAME.to_string(),
            vendor: VENDOR.to_string(),
            kind: ProcessorKind::Effect,
        },
    }
}

fn params() -> Vec<ParamDescriptor> {
    let scales: Vec<&'static str> = SCALES.iter().map(|scale| scale.label).collect();
    let ranges: Vec<&'static str> = RANGES.iter().map(|range| range.label).collect();
    let mut params = vec![
        ParamDescriptor::choice(KEY, KEY_NAME, &NOTE_NAMES, KEY_DEFAULT),
        ParamDescriptor::choice(SCALE, SCALE_NAME, &scales, SCALE_DEFAULT),
        ms_linear_param(SPEED, SPEED_NAME, SPEED_RANGE, SPEED_DEFAULT),
        percent_param(HUMANIZE, HUMANIZE_NAME, HUMANIZE_RANGE, HUMANIZE_DEFAULT),
        toggle_param(KEEP_FORMANTS, KEEP_FORMANTS_NAME, KEEP_FORMANTS_DEFAULT),
        percent_param(MIX, MIX_NAME, MIX_RANGE, MIX_DEFAULT),
        ParamDescriptor::continuous(
            REFERENCE,
            REFERENCE_NAME,
            REFERENCE_RANGE,
            REFERENCE_DEFAULT,
            ParamUnit::Hertz,
            ParamCurve::Linear,
        ),
        toggle_param(LOW_LATENCY, LOW_LATENCY_NAME, LOW_LATENCY_DEFAULT),
        ParamDescriptor::choice(RANGE, RANGE_NAME, &ranges, RANGE_DEFAULT),
    ];
    for (offset, name) in (0..).zip(NOTE_PARAM_NAMES) {
        params.push(toggle_param(NOTE_FIRST + offset, name, NOTE_DEFAULT));
    }
    params.push(ParamDescriptor::choice(
        TARGET,
        TARGET_NAME,
        &TARGETS,
        TARGET_DEFAULT,
    ));
    params.push(ParamDescriptor::choice(
        FALLBACK,
        FALLBACK_NAME,
        &FALLBACKS,
        FALLBACK_DEFAULT,
    ));
    params
}

/// Creates correctors whose processor and controller share one readout.
pub(in crate::builtin) struct CorrectorFactory {
    info: ProcessorInfo,
}

impl ProcessorFactory for CorrectorFactory {
    fn info(&self) -> &ProcessorInfo {
        &self.info
    }

    fn create(&self, state: &ProcessorState) -> Result<ProcessorInstance, PluginError> {
        let params = params();
        let shared = Arc::new(Shared::default());
        let mut processor: Box<dyn Processor> =
            Box::new(EffectProcessor::new(PitchCorrector::new(shared.clone())));
        apply_params(processor.as_mut(), &params, state);
        Ok(ProcessorInstance {
            processor,
            controller: Box::new(CorrectorController { params, shared }),
        })
    }
}

/// The latest analysis, packed two values to a word. Zero is no reading.
#[derive(Default)]
struct Shared {
    /// Frequency heard in Hz (high half) and its pitch in MIDI keys.
    heard: AtomicU64,
    /// Target MIDI key (high half) and the shift in semitones.
    target: AtomicU64,
}

/// Packs two floats into one word.
fn pack(high: f32, low: f32) -> u64 {
    u64::from(high.to_bits()) << HIGH_SHIFT | u64::from(low.to_bits())
}

/// The two floats a word holds.
fn unpack(word: u64) -> (f32, f32) {
    (
        f32::from_bits((word >> HIGH_SHIFT) as u32),
        f32::from_bits(word as u32),
    )
}

/// A MIDI key as a byte.
fn key_byte(key: f32) -> u8 {
    key.round().clamp(0.0, f32::from(u8::MAX)) as u8
}

impl Shared {
    fn clear(&self) {
        self.heard.store(NO_READING, Ordering::Relaxed);
        self.target.store(NO_READING, Ordering::Relaxed);
    }

    fn reading(&self) -> Option<CorrectionReading> {
        let heard = self.heard.load(Ordering::Relaxed);
        let target = self.target.load(Ordering::Relaxed);
        if heard == NO_READING || target == NO_READING {
            return None;
        }
        let (frequency, pitch) = unpack(heard);
        let (target, shift) = unpack(target);
        let key = pitch.round();
        Some(CorrectionReading {
            input: PitchReading {
                frequency,
                key: key_byte(key),
                cents: (pitch - key) * CENTS_PER_SEMITONE as f32,
            },
            target: key_byte(target),
            shift_cents: shift * CENTS_PER_SEMITONE as f32,
        })
    }
}

/// Serves the corrector's parameters and its latest reading.
struct CorrectorController {
    params: Vec<ParamDescriptor>,
    shared: Arc<Shared>,
}

impl Controller for CorrectorController {
    fn params(&self) -> &[ParamDescriptor] {
        &self.params
    }

    fn readout(&self) -> Option<Readout> {
        Some(Readout::Correction(self.shared.reading()))
    }
}

/// `value` inside `range`, or `fallback` for NaN.
fn limit(value: f64, range: (f64, f64), fallback: f64) -> f64 {
    if value.is_nan() {
        fallback
    } else {
        value.clamp(range.0, range.1)
    }
}

/// A choice value as an index below `count`.
fn index(value: f64, count: usize, fallback: usize) -> usize {
    if value.is_nan() {
        fallback
    } else {
        (value.round().max(0.0) as usize).min(count - 1)
    }
}

/// One-pole coefficient that reaches 63% of a step in `ms` at `frames_per_second`.
fn glide_coef(ms: f64, frames_per_second: f64) -> f64 {
    let frames = ms / MS_PER_SECOND * frames_per_second;
    if frames <= 0.0 {
        0.0
    } else {
        (-1.0 / frames).exp()
    }
}

/// The pitch classes, C first, that `key` and `scale` allow.
pub fn scale_mask(key: usize, scale: usize, notes: [bool; PITCH_CLASSES]) -> [bool; PITCH_CLASSES] {
    if scale == CUSTOM_SCALE {
        return notes;
    }
    let mut mask = [false; PITCH_CLASSES];
    for step in SCALES[scale.min(SCALES.len() - 1)].steps {
        mask[(key + usize::from(*step)) % PITCH_CLASSES] = true;
    }
    mask
}

/// MIDI notes held now, oldest first. Fixed size, so it never allocates.
struct HeldNotes {
    keys: [u8; MAX_HELD],
    count: usize,
}

impl HeldNotes {
    const fn new() -> Self {
        Self {
            keys: [0; MAX_HELD],
            count: 0,
        }
    }

    /// Holds `key` as the newest note. A full list drops its oldest.
    fn press(&mut self, key: u8) {
        self.release(key);
        if self.count == MAX_HELD {
            self.keys.copy_within(1.., 0);
            self.count -= 1;
        }
        self.keys[self.count] = key;
        self.count += 1;
    }

    fn release(&mut self, key: u8) {
        if let Some(at) = self.keys[..self.count].iter().position(|held| *held == key) {
            self.keys.copy_within(at + 1..self.count, at);
            self.count -= 1;
        }
    }

    fn clear(&mut self) {
        self.count = 0;
    }

    fn newest(&self) -> Option<u8> {
        self.count.checked_sub(1).map(|last| self.keys[last])
    }
}

pub(super) struct PitchCorrector {
    rate: f64,
    /// Follow held MIDI notes instead of the scale.
    midi: bool,
    /// With MIDI on and no note held, leave the input as it is.
    pass_through: bool,
    held: HeldNotes,
    key: usize,
    scale: usize,
    speed_ms: f64,
    humanize: f64,
    keep_formants: bool,
    reference: f64,
    low_latency: bool,
    range: usize,
    /// The note switches, C first.
    notes: [bool; PITCH_CLASSES],
    /// Pitch classes the input may land on, C first.
    mask: [bool; PITCH_CLASSES],
    detector: PitchDetector,
    taps: TapShifter,
    /// Half shifter windows of the normal and low latency modes, in frames.
    halves: [usize; 2],
    formants: FormantWarp,
    formants_low: FormantWarp,
    lines: [DelayLine; CHANNELS],
    mix: SmoothedParam,
    /// Note the input is pulled to, as a MIDI key.
    note: Option<i32>,
    /// Slow average of the input pitch, in MIDI keys, for humanize.
    slow: f64,
    /// Shift the glide is heading for, in semitones.
    target: f64,
    /// Current shift, in semitones.
    shift: f64,
    /// Per-frame glide coefficient.
    glide: f64,
    /// Per-analysis coefficient of the slow pitch.
    settle: f64,
    shared: Arc<Shared>,
}

impl PitchCorrector {
    fn new(shared: Arc<Shared>) -> Self {
        let mut corrector = Self {
            rate: DEFAULT_SAMPLE_RATE,
            midi: TARGET_DEFAULT == MIDI_TARGET,
            pass_through: FALLBACK_DEFAULT == PASS_THROUGH,
            held: HeldNotes::new(),
            key: KEY_DEFAULT,
            scale: SCALE_DEFAULT,
            speed_ms: SPEED_DEFAULT,
            humanize: HUMANIZE_DEFAULT,
            keep_formants: KEEP_FORMANTS_DEFAULT,
            reference: REFERENCE_DEFAULT,
            low_latency: LOW_LATENCY_DEFAULT,
            range: RANGE_DEFAULT,
            notes: [NOTE_DEFAULT; PITCH_CLASSES],
            mask: [true; PITCH_CLASSES],
            detector: PitchDetector::default(),
            taps: TapShifter::default(),
            halves: [1, 1],
            formants: FormantWarp::default(),
            formants_low: FormantWarp::default(),
            lines: [(); CHANNELS].map(|()| DelayLine::default()),
            mix: SmoothedParam::new(MIX_DEFAULT as f32),
            note: None,
            slow: 0.0,
            target: 0.0,
            shift: 0.0,
            glide: 0.0,
            settle: 0.0,
            shared,
        };
        corrector.update();
        corrector
    }

    fn hop(&self) -> usize {
        if self.low_latency {
            LOW_LATENCY_HOP
        } else {
            DETECT_HOP
        }
    }

    fn update(&mut self) {
        self.glide = glide_coef(self.speed_ms, self.rate);
        self.settle = glide_coef(HUMANIZE_SMOOTHING_MS, self.rate / self.hop() as f64);
        self.mask = scale_mask(self.key, self.scale, self.notes);
        let range = &RANGES[self.range];
        self.detector.set_range(range.low, range.high);
        self.detector.set_hop(self.hop());
        self.taps
            .set_half(self.halves[usize::from(self.low_latency)]);
    }

    /// The formant warp of the current mode.
    fn warp(&mut self) -> &mut FormantWarp {
        if self.low_latency {
            &mut self.formants_low
        } else {
            &mut self.formants
        }
    }

    fn formant_latency(&self) -> usize {
        match (self.keep_formants, self.low_latency) {
            (false, _) => 0,
            (true, false) => self.formants.latency(),
            (true, true) => self.formants_low.latency(),
        }
    }

    /// Whether the scale allows `note`.
    fn allowed(&self, note: i32) -> bool {
        self.mask[note.rem_euclid(PITCH_CLASSES as i32) as usize]
    }

    /// The allowed note nearest `pitch` (in MIDI keys), keeping the current
    /// one unless another is clearly nearer. `None` when no note is allowed.
    fn nearest(&self, pitch: f64) -> Option<i32> {
        let center = pitch.round() as i32;
        let best = (center - NOTE_SEARCH..=center + NOTE_SEARCH)
            .filter(|note| self.allowed(*note))
            .min_by(|a, b| {
                (f64::from(*a) - pitch)
                    .abs()
                    .total_cmp(&(f64::from(*b) - pitch).abs())
            })?;
        Some(match self.note {
            Some(current)
                if self.allowed(current)
                    && (f64::from(current) - pitch).abs()
                        <= (f64::from(best) - pitch).abs() + NOTE_HYSTERESIS =>
            {
                current
            }
            _ => best,
        })
    }

    /// The note to pull `pitch` to: the newest held MIDI note in MIDI mode,
    /// else the nearest allowed one. `None` leaves the input alone.
    fn choose(&self, pitch: f64) -> Option<i32> {
        if self.midi {
            if let Some(key) = self.held.newest() {
                return Some(i32::from(key));
            }
            if self.pass_through {
                return None;
            }
        }
        self.nearest(pitch)
    }

    /// Picks a new target shift from the latest analysis.
    fn retarget(&mut self) {
        let Some(found) = self.detector.latest() else {
            self.note = None;
            self.target = 0.0;
            self.taps.set_period(None);
            self.shared.clear();
            return;
        };
        self.taps.set_period(Some(self.rate / found.frequency));
        let pitch =
            REFERENCE_KEY + SEMITONES_PER_OCTAVE * (found.frequency / self.reference).log2();
        let Some(note) = self.choose(pitch) else {
            self.note = None;
            self.target = 0.0;
            self.shared.clear();
            return;
        };
        if self.note == Some(note) {
            self.slow = pitch + (self.slow - pitch) * self.settle;
        } else {
            self.slow = pitch;
        }
        self.note = Some(note);
        self.target = f64::from(note) + self.humanize * (pitch - self.slow) - pitch;
        self.shared.heard.store(
            pack(found.frequency as f32, pitch as f32),
            Ordering::Relaxed,
        );
        self.shared
            .target
            .store(pack(note as f32, self.target as f32), Ordering::Relaxed);
    }
}

impl Effect for PitchCorrector {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.rate = sample_rate;
        self.mix.set_rate(sample_rate);
        self.mix.snap();
        self.detector.allocate(sample_rate, self.hop());
        self.formants.allocate(sample_rate);
        self.formants_low
            .allocate_frame(sample_rate, LOW_LATENCY_FORMANT_SECONDS);
        self.halves = [
            ms_to_frames(SHIFT_WINDOW_MS, sample_rate) / 2,
            ms_to_frames(LOW_LATENCY_WINDOW_MS, sample_rate) / 2,
        ];
        let capacity = ms_to_frames(SHIFT_WINDOW_MS, sample_rate) + self.formants.latency() + 4;
        for line in &mut self.lines {
            line.allocate(capacity);
        }
        self.update();
        self.reset();
    }

    fn reset(&mut self) {
        for line in &mut self.lines {
            line.clear();
        }
        self.detector.clear();
        self.formants.reset();
        self.formants_low.reset();
        self.taps.reset();
        self.held.clear();
        self.note = None;
        self.target = 0.0;
        self.shift = 0.0;
        self.shared.clear();
    }

    fn set_param(&mut self, id: u32, value: f64) {
        match id {
            KEY => self.key = index(value, NOTE_NAMES.len(), KEY_DEFAULT),
            SCALE => self.scale = index(value, SCALES.len(), SCALE_DEFAULT),
            SPEED => self.speed_ms = limit(value, SPEED_RANGE, SPEED_DEFAULT),
            HUMANIZE => self.humanize = limit(value, HUMANIZE_RANGE, HUMANIZE_DEFAULT),
            REFERENCE => self.reference = limit(value, REFERENCE_RANGE, REFERENCE_DEFAULT),
            RANGE => self.range = index(value, RANGES.len(), RANGE_DEFAULT),
            KEEP_FORMANTS => {
                let keep = is_on(value);
                if keep != self.keep_formants {
                    self.keep_formants = keep;
                    self.warp().reset();
                }
            }
            LOW_LATENCY => {
                let low = is_on(value);
                if low != self.low_latency {
                    self.low_latency = low;
                    self.warp().reset();
                    self.taps.reset();
                }
            }
            MIX => {
                self.mix.set(limit(value, MIX_RANGE, MIX_DEFAULT) as f32);
                return;
            }
            id if (NOTE_FIRST..NOTE_FIRST + PITCH_CLASSES as u32).contains(&id) => {
                self.notes[(id - NOTE_FIRST) as usize] = is_on(value);
            }
            TARGET => {
                self.midi = index(value, TARGETS.len(), TARGET_DEFAULT) == MIDI_TARGET;
                self.retarget();
            }
            FALLBACK => {
                self.pass_through = index(value, FALLBACKS.len(), FALLBACK_DEFAULT) == PASS_THROUGH;
                self.retarget();
            }
            _ => return,
        }
        self.update();
    }

    fn accepts_notes(&self) -> bool {
        true
    }

    fn note(&mut self, kind: &EventKind) {
        match kind {
            EventKind::NoteOn(note) => self.held.press(note.key),
            EventKind::NoteOff(note) => self.held.release(note.key),
            EventKind::AllNotesOff => self.held.clear(),
            EventKind::PitchBend { .. }
            | EventKind::NoteExpression(_)
            | EventKind::Param { .. } => return,
        }
        if self.midi {
            self.retarget();
        }
    }

    fn render(
        &mut self,
        inputs: [&[f32]; CHANNELS],
        outputs: [&mut [f32]; CHANNELS],
        _transport: &TransportInfo,
    ) {
        let [left_in, right_in] = inputs;
        let [left_out, right_out] = outputs;
        let aligned_delay = self.taps.half() + 1 + self.formant_latency();
        let keep_formants = self.keep_formants;
        for frame in 0..left_in.len() {
            let dry = [left_in[frame], right_in[frame]];
            if self.detector.push(0.5 * (dry[0] + dry[1])) {
                self.retarget();
            }
            self.shift = self.target + (self.shift - self.target) * self.glide;
            let ratio = 2.0_f64.powf(self.shift / SEMITONES_PER_OCTAVE);
            let taps = self.taps.taps();
            let mut wet = [0.0; CHANNELS];
            let mut aligned = [0.0; CHANNELS];
            for (((line, sample), wet), aligned) in self
                .lines
                .iter_mut()
                .zip(dry)
                .zip(&mut wet)
                .zip(&mut aligned)
            {
                line.push(sample);
                *wet = taps.read(line);
                *aligned = line.read(aligned_delay);
            }
            if keep_formants {
                wet = self.warp().tick(wet, ratio);
            }
            let mix = self.mix.peek(frame);
            left_out[frame] = aligned[0] * (1.0 - mix) + wet[0] * mix;
            right_out[frame] = aligned[1] * (1.0 - mix) + wet[1] * mix;
            self.taps.advance(self.taps.speed(ratio));
        }
        self.mix.advance(left_in.len());
    }

    fn latency(&self) -> u32 {
        (self.taps.half() + self.formant_latency()) as u32
    }
}
