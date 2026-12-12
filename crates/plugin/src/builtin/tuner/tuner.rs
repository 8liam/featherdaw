//! The tuner processor and its controller.
//!
//! The processor copies its input to its output and runs a YIN detector on
//! the mono sum. Each analysis smooths the pitch (in MIDI keys) and stores
//! it with the frequency in one atomic that the controller shares, so the
//! editor reads it without locks. After a few analyses with no pitch the
//! reading clears.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use super::config::*;
use crate::builtin::dsp::{
    CENTS_PER_SEMITONE, NOTE_NAMES, PitchDetector, REFERENCE_KEY, SEMITONES_PER_OCTAVE,
};
use crate::builtin::effect::{Effect, EffectProcessor, VENDOR};
use crate::builtin::factory::apply_params;
use crate::config::CHANNELS;
use crate::error::PluginError;
use crate::param::{ParamCurve, ParamDescriptor, ParamUnit};
use crate::processor::TransportInfo;
use crate::registry::{
    Controller, PitchReading, ProcessorFactory, ProcessorInfo, ProcessorInstance, ProcessorKind,
    Readout,
};
use crate::state::{ProcessorId, ProcessorState};

/// Registry entry of the tuner.
pub(in crate::builtin) fn factory() -> TunerFactory {
    TunerFactory {
        info: ProcessorInfo {
            id: ProcessorId::new(TUNER_ID),
            name: NAME.to_string(),
            vendor: VENDOR.to_string(),
            kind: ProcessorKind::Effect,
        },
    }
}

fn params() -> Vec<ParamDescriptor> {
    vec![ParamDescriptor::continuous(
        REFERENCE,
        REFERENCE_NAME,
        REFERENCE_RANGE,
        REFERENCE_DEFAULT,
        ParamUnit::Hertz,
        ParamCurve::Linear,
    )]
}

/// The name and octave of a MIDI key, such as `A4` for 69.
pub fn note_name(key: u8) -> String {
    let octave = i32::from(key) / SEMITONES_PER_OCTAVE as i32 - OCTAVE_OFFSET;
    let name = NOTE_NAMES[usize::from(key) % NOTE_NAMES.len()];
    format!("{name}{octave}")
}

/// Creates tuners whose processor and controller share one reading.
pub(in crate::builtin) struct TunerFactory {
    info: ProcessorInfo,
}

impl ProcessorFactory for TunerFactory {
    fn info(&self) -> &ProcessorInfo {
        &self.info
    }

    fn create(&self, state: &ProcessorState) -> Result<ProcessorInstance, PluginError> {
        let params = params();
        let reading = Arc::new(AtomicU64::new(NO_READING));
        let mut processor: Box<dyn crate::processor::Processor> =
            Box::new(EffectProcessor::new(Tuner::new(reading.clone())));
        apply_params(processor.as_mut(), &params, state);
        Ok(ProcessorInstance {
            processor,
            controller: Box::new(TunerController { params, reading }),
        })
    }
}

/// Packs a frequency and a pitch in MIDI keys into one word.
fn pack(frequency: f32, pitch: f32) -> u64 {
    u64::from(frequency.to_bits()) << FREQUENCY_SHIFT | u64::from(pitch.to_bits())
}

/// The reading a packed word holds.
fn unpack(word: u64) -> Option<PitchReading> {
    if word == NO_READING {
        return None;
    }
    let frequency = f32::from_bits((word >> FREQUENCY_SHIFT) as u32);
    let pitch = f32::from_bits(word as u32);
    let key = pitch.round();
    Some(PitchReading {
        frequency,
        key: key.clamp(0.0, f32::from(u8::MAX)) as u8,
        cents: (pitch - key) * CENTS_PER_SEMITONE as f32,
    })
}

/// Serves the tuner's parameters and its latest reading.
struct TunerController {
    params: Vec<ParamDescriptor>,
    reading: Arc<AtomicU64>,
}

impl Controller for TunerController {
    fn params(&self) -> &[ParamDescriptor] {
        &self.params
    }

    fn readout(&self) -> Option<Readout> {
        Some(Readout::Pitch(unpack(self.reading.load(Ordering::Relaxed))))
    }
}

struct Tuner {
    reference: f64,
    detector: PitchDetector,
    /// Smoothed pitch in MIDI keys, while there is one.
    pitch: Option<f64>,
    /// Analyses in a row without a pitch.
    misses: u32,
    reading: Arc<AtomicU64>,
}

impl Tuner {
    fn new(reading: Arc<AtomicU64>) -> Self {
        Self {
            reference: REFERENCE_DEFAULT,
            detector: PitchDetector::default(),
            pitch: None,
            misses: 0,
            reading,
        }
    }

    fn analysed(&mut self) {
        let Some(found) = self.detector.latest() else {
            self.misses = self.misses.saturating_add(1);
            if self.misses >= HOLD_ANALYSES {
                self.pitch = None;
                self.reading.store(NO_READING, Ordering::Relaxed);
            }
            return;
        };
        self.misses = 0;
        let heard =
            REFERENCE_KEY + SEMITONES_PER_OCTAVE * (found.frequency / self.reference).log2();
        let pitch = match self.pitch {
            Some(last) if (heard - last).abs() < SMOOTHING_SPAN => {
                heard + (last - heard) * SMOOTHING
            }
            _ => heard,
        };
        self.pitch = Some(pitch);
        let frequency =
            self.reference * 2.0_f64.powf((pitch - REFERENCE_KEY) / SEMITONES_PER_OCTAVE);
        self.reading
            .store(pack(frequency as f32, pitch as f32), Ordering::Relaxed);
    }
}

impl Effect for Tuner {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.detector.allocate(sample_rate, DETECT_HOP);
        self.reset();
    }

    fn reset(&mut self) {
        self.detector.clear();
        self.pitch = None;
        self.misses = 0;
        self.reading.store(NO_READING, Ordering::Relaxed);
    }

    fn set_param(&mut self, id: u32, value: f64) {
        if id == REFERENCE {
            self.reference = if value.is_nan() {
                REFERENCE_DEFAULT
            } else {
                value.clamp(REFERENCE_RANGE.0, REFERENCE_RANGE.1)
            };
            // The smoothed pitch was measured against the old reference.
            self.pitch = None;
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
        left_out.copy_from_slice(left_in);
        right_out.copy_from_slice(right_in);
        for (left, right) in left_in.iter().zip(right_in) {
            if self.detector.push(0.5 * (left + right)) {
                self.analysed();
            }
        }
    }
}
