//! The vocoder processor.
//!
//! The input (the modulator, usually a voice), summed to mono, is split
//! into log-spaced bands and each band's level is followed. The carrier, an
//! internal oscillator chord or noise, the sidechain key (a synth sent to
//! this track's sidechain), or up to eight internal voices playing the notes
//! routed to this track (MIDI mode), goes through matching bands,
//! optionally shifted, and each band is scaled by the level the input has
//! there. A high band of the input can be mixed back in so consonants
//! stay clear. The result is the same on both channels.

use std::sync::Arc;

use super::band_tap::BandTap;
use super::carrier::{NotePool, Osc, PoolTiming, Wave, spread};
use super::config::*;
use super::filter::BandPass;
use crate::PluginError;
use crate::builtin::dsp::{SmoothedParam, db_to_lin, flush_denormal, time_coef};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, VENDOR, db_param, hz_param, ms_linear_param,
    ms_param, number_param, percent_param, stepped_param,
};
use crate::builtin::factory::apply_params;
use crate::config::CHANNELS;
use crate::layout::CurvePoints;
use crate::param::ParamDescriptor;
use crate::processor::{EventKind, TransportInfo};
use crate::registry::{
    Controller, ProcessorFactory, ProcessorInfo, ProcessorInstance, ProcessorKind,
};
use crate::state::{ProcessorId, ProcessorState};
use crate::visual::{MeterReading, MeterTap};

/// Registry entry, with live band and level meters for the editor.
pub(in crate::builtin) fn factory() -> VocoderFactory {
    VocoderFactory(ProcessorInfo {
        id: ProcessorId::new(VOCODER_ID),
        name: NAME.to_string(),
        vendor: VENDOR.to_string(),
        kind: ProcessorKind::Effect,
    })
}

/// Creates the processor and its controller around a band tap and a meter
/// tap.
pub(in crate::builtin) struct VocoderFactory(ProcessorInfo);

impl ProcessorFactory for VocoderFactory {
    fn info(&self) -> &ProcessorInfo {
        &self.0
    }

    fn create(&self, state: &ProcessorState) -> Result<ProcessorInstance, PluginError> {
        let params = params();
        let (bands, meter) = (BandTap::new(), MeterTap::shared());
        let vocoder = Vocoder::new(Arc::clone(&bands));
        let mut processor = EffectProcessor::metered(vocoder, Arc::clone(&meter));
        apply_params(&mut processor, &params, state);
        Ok(ProcessorInstance {
            processor: Box::new(processor),
            controller: Box::new(VocoderController {
                params,
                bands,
                meter,
            }),
        })
    }
}

/// Serves the parameters, the band levels and the meters.
pub(super) struct VocoderController {
    params: Vec<ParamDescriptor>,
    pub(super) bands: Arc<BandTap>,
    meter: Arc<MeterTap>,
}

impl Controller for VocoderController {
    fn params(&self) -> &[ParamDescriptor] {
        &self.params
    }

    /// The input's band levels, drawn as bars behind the filter bank.
    fn spectrum(&self) -> Option<CurvePoints> {
        Some(self.bands.bars())
    }

    fn meters(&self) -> Option<MeterReading> {
        Some(self.meter.reading())
    }
}

fn params() -> Vec<ParamDescriptor> {
    vec![
        ParamDescriptor::choice(BANDS, BANDS_NAME, &BANDS_LABELS, BANDS_DEFAULT),
        ParamDescriptor::choice(CARRIER, CARRIER_NAME, &CARRIER_LABELS, CARRIER_DEFAULT),
        stepped_param(PITCH, PITCH_NAME, PITCH_RANGE, PITCH_DEFAULT),
        ParamDescriptor::choice(CHORD, CHORD_NAME, &CHORD_LABELS, CHORD_DEFAULT),
        hz_param(LOW, LOW_NAME, LOW_RANGE, LOW_DEFAULT),
        hz_param(HIGH, HIGH_NAME, HIGH_RANGE, HIGH_DEFAULT),
        number_param(SHIFT, SHIFT_NAME, SHIFT_RANGE, SHIFT_DEFAULT),
        number_param(WIDTH, WIDTH_NAME, WIDTH_RANGE, WIDTH_DEFAULT),
        ms_param(ATTACK, ATTACK_NAME, ATTACK_RANGE, ATTACK_DEFAULT),
        ms_param(RELEASE, RELEASE_NAME, RELEASE_RANGE, RELEASE_DEFAULT),
        db_param(OUTPUT, OUTPUT_NAME, OUTPUT_RANGE, OUTPUT_DEFAULT),
        percent_param(MIX, MIX_NAME, MIX_RANGE, MIX_DEFAULT),
        ParamDescriptor::choice(SOURCE, SOURCE_NAME, &SOURCE_LABELS, SOURCE_DEFAULT),
        percent_param(
            SIBILANCE,
            SIBILANCE_NAME,
            SIBILANCE_RANGE,
            SIBILANCE_DEFAULT,
        ),
        ms_linear_param(GLIDE, GLIDE_NAME, GLIDE_RANGE, GLIDE_DEFAULT),
        ms_param(
            NOTE_RELEASE,
            NOTE_RELEASE_NAME,
            NOTE_RELEASE_RANGE,
            NOTE_RELEASE_DEFAULT,
        ),
        percent_param(DETUNE, DETUNE_NAME, DETUNE_RANGE, DETUNE_DEFAULT),
    ]
}

#[derive(Clone, Copy, Default)]
struct Band {
    modulator: [BandPass; 2],
    carrier: [BandPass; 2],
    level: f32,
    /// Carrier band centre in hertz, for the band meters.
    centre: f32,
}

impl Band {
    fn reset(&mut self) {
        self.modulator.iter_mut().for_each(BandPass::reset);
        self.carrier.iter_mut().for_each(BandPass::reset);
        self.level = 0.0;
    }
}

/// Deterministic white noise in -1..1.
struct Noise(u32);

impl Noise {
    #[inline]
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

pub(super) struct Vocoder {
    rate: f64,
    bands: usize,
    carrier: u32,
    source: usize,
    pitch: f64,
    chord: usize,
    low: f64,
    high: f64,
    shift: f64,
    width: f64,
    attack: f64,
    release: f64,
    attack_coef: f32,
    release_coef: f32,
    makeup: f32,
    filters: [Band; MAX_BANDS],
    voices: [Osc; MAX_VOICES],
    /// The MIDI mode voices, their timing and the supersaw detune.
    notes: NotePool,
    timing: PoolTiming,
    glide: f64,
    note_release: f64,
    ratios: [f64; SUPERSAW_SAWS],
    noise: Noise,
    sibilance_filters: [BandPass; 2],
    sibilance: SmoothedParam,
    output: SmoothedParam,
    mix: SmoothedParam,
    tap: Arc<BandTap>,
}

impl Vocoder {
    pub(super) fn new(tap: Arc<BandTap>) -> Self {
        let mut vocoder = Self {
            rate: DEFAULT_SAMPLE_RATE,
            bands: BAND_COUNTS[BANDS_DEFAULT],
            carrier: CARRIER_DEFAULT as u32,
            source: SOURCE_DEFAULT,
            pitch: PITCH_DEFAULT,
            chord: CHORD_DEFAULT,
            low: LOW_DEFAULT,
            high: HIGH_DEFAULT,
            shift: SHIFT_DEFAULT,
            width: WIDTH_DEFAULT,
            attack: ATTACK_DEFAULT,
            release: RELEASE_DEFAULT,
            attack_coef: 0.0,
            release_coef: 0.0,
            makeup: 1.0,
            filters: [Band::default(); MAX_BANDS],
            voices: [Osc::default(); MAX_VOICES],
            notes: NotePool::new(),
            timing: PoolTiming {
                rate: DEFAULT_SAMPLE_RATE,
                attack_coef: 0.0,
                release_coef: 0.0,
                glide_frames: 0,
            },
            glide: GLIDE_DEFAULT,
            note_release: NOTE_RELEASE_DEFAULT,
            ratios: spread(DETUNE_DEFAULT),
            noise: Noise(NOISE_SEED),
            sibilance_filters: [BandPass::default(); 2],
            sibilance: SmoothedParam::new(SIBILANCE_DEFAULT as f32),
            output: SmoothedParam::new(1.0),
            mix: SmoothedParam::new(MIX_DEFAULT as f32),
            tap,
        };
        vocoder.tune_bands();
        vocoder.tune_voices();
        vocoder.tune_envelopes();
        vocoder
    }

    fn tune_bands(&mut self) {
        let count = self.bands.clamp(2, MAX_BANDS);
        let top = self.rate * MAX_BAND_RATIO;
        let ratio = (self.high / self.low).powf(1.0 / (count - 1) as f64);
        let q = ratio.sqrt() / (ratio - 1.0) / self.width;
        let shift = 2.0_f64.powf(self.shift / 12.0);
        self.makeup = (MAKEUP * (count as f64 / MAKEUP_BANDS).powf(MAKEUP_POWER)) as f32;
        for (index, band) in self.filters.iter_mut().take(count).enumerate() {
            let centre = (self.low * ratio.powi(index as i32)).min(top);
            let moved = (centre * shift).min(top);
            for filter in &mut band.modulator {
                filter.tune(centre, q, self.rate);
            }
            for filter in &mut band.carrier {
                filter.tune(moved, q, self.rate);
            }
            band.centre = moved as f32;
        }
        let corner = SIBILANCE_HZ.min(top);
        for filter in &mut self.sibilance_filters {
            filter.tune(corner, SIBILANCE_Q, self.rate);
        }
    }

    /// Switches to `count` bands. Bands that start playing again begin from
    /// silence, so their stale filter memory cannot click.
    fn set_band_count(&mut self, count: usize) {
        let old = self.bands.clamp(2, MAX_BANDS);
        self.bands = count;
        for band in self
            .filters
            .iter_mut()
            .take(count.clamp(2, MAX_BANDS))
            .skip(old)
        {
            band.reset();
        }
        self.tune_bands();
    }

    fn tune_voices(&mut self) {
        let chord = CHORDS[self.chord.min(CHORDS.len() - 1)];
        for (index, voice) in self.voices.iter_mut().enumerate() {
            let offset = chord.get(index).copied().unwrap_or(0.0);
            let freq = A4_HZ * 2.0_f64.powf((self.pitch + offset - A4_NOTE) / 12.0);
            voice.tune(freq, self.rate);
        }
    }

    fn tune_envelopes(&mut self) {
        self.attack_coef = time_coef(self.attack, self.rate);
        self.release_coef = time_coef(self.release, self.rate);
        self.timing = PoolTiming {
            rate: self.rate,
            attack_coef: time_coef(NOTE_ATTACK_MS, self.rate),
            release_coef: time_coef(self.note_release, self.rate),
            glide_frames: (self.glide * self.rate / 1_000.0).round() as u32,
        };
    }

    /// The chord's semitone offsets.
    fn chord(&self) -> &'static [f64] {
        CHORDS[self.chord.min(CHORDS.len() - 1)]
    }

    #[inline]
    fn carrier(&mut self) -> f32 {
        let wave = match self.carrier {
            PULSE => Wave::Pulse,
            SUPERSAW => Wave::Supersaw,
            _ => Wave::Saw,
        };
        let (tone, gate) = if self.source == SOURCE_MIDI {
            self.notes.next(wave, &self.ratios, &self.timing)
        } else if self.carrier == NOISE {
            (0.0, 1.0)
        } else {
            let voices = self.chord().len();
            let mut tone = 0.0;
            for voice in self.voices.iter_mut().take(voices) {
                tone += voice.next(wave, &self.ratios);
            }
            (tone / voices as f64, 1.0)
        };
        let tone = tone as f32;
        match self.carrier {
            NOISE => self.noise.next() * gate,
            SAW_NOISE => tone * (1.0 - NOISE_BLEND) + self.noise.next() * NOISE_BLEND * gate,
            _ => tone,
        }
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

/// A choice index from `value`, at most `last`.
fn choice(value: f64, last: usize, fallback: usize) -> usize {
    limit(value, (0.0, last as f64), fallback as f64).round() as usize
}

impl Effect for Vocoder {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        for param in [&mut self.sibilance, &mut self.output, &mut self.mix] {
            param.set_rate(sample_rate);
            param.snap();
        }
        self.rate = sample_rate;
        self.tune_bands();
        self.tune_voices();
        self.tune_envelopes();
        self.notes.retune(sample_rate);
        self.reset();
    }

    fn reset(&mut self) {
        self.filters.iter_mut().for_each(Band::reset);
        self.sibilance_filters.iter_mut().for_each(BandPass::reset);
        self.voices.iter_mut().for_each(Osc::restart);
        self.notes.clear();
        self.noise = Noise(NOISE_SEED);
    }

    fn set_param(&mut self, id: u32, value: f64) {
        match id {
            BANDS => {
                let index = choice(value, BAND_COUNTS.len() - 1, BANDS_DEFAULT);
                self.set_band_count(BAND_COUNTS[index]);
            }
            SOURCE => {
                let source = choice(value, SOURCE_LABELS.len() - 1, SOURCE_DEFAULT);
                if source != self.source && self.source == SOURCE_MIDI {
                    self.notes.release_all();
                }
                self.source = source;
            }
            GLIDE => {
                self.glide = limit(value, GLIDE_RANGE, GLIDE_DEFAULT);
                self.tune_envelopes();
            }
            NOTE_RELEASE => {
                self.note_release = limit(value, NOTE_RELEASE_RANGE, NOTE_RELEASE_DEFAULT);
                self.tune_envelopes();
            }
            DETUNE => self.ratios = spread(limit(value, DETUNE_RANGE, DETUNE_DEFAULT)),
            SIBILANCE => self
                .sibilance
                .set(limit(value, SIBILANCE_RANGE, SIBILANCE_DEFAULT) as f32),
            CARRIER => {
                let last = CARRIER_LABELS.len() - 1;
                self.carrier = choice(value, last, CARRIER_DEFAULT) as u32;
            }
            PITCH => {
                self.pitch = limit(value, PITCH_RANGE, PITCH_DEFAULT).round();
                self.tune_voices();
            }
            CHORD => {
                self.chord = choice(value, CHORDS.len() - 1, CHORD_DEFAULT);
                self.tune_voices();
            }
            LOW => {
                self.low = limit(value, LOW_RANGE, LOW_DEFAULT);
                self.tune_bands();
            }
            HIGH => {
                self.high = limit(value, HIGH_RANGE, HIGH_DEFAULT);
                self.tune_bands();
            }
            SHIFT => {
                self.shift = limit(value, SHIFT_RANGE, SHIFT_DEFAULT);
                self.tune_bands();
            }
            WIDTH => {
                self.width = limit(value, WIDTH_RANGE, WIDTH_DEFAULT);
                self.tune_bands();
            }
            ATTACK => {
                self.attack = limit(value, ATTACK_RANGE, ATTACK_DEFAULT);
                self.tune_envelopes();
            }
            RELEASE => {
                self.release = limit(value, RELEASE_RANGE, RELEASE_DEFAULT);
                self.tune_envelopes();
            }
            OUTPUT => self
                .output
                .set(db_to_lin(limit(value, OUTPUT_RANGE, OUTPUT_DEFAULT) as f32)),
            MIX => self.mix.set(limit(value, MIX_RANGE, MIX_DEFAULT) as f32),
            _ => {}
        }
    }

    fn render(
        &mut self,
        inputs: [&[f32]; CHANNELS],
        outputs: [&mut [f32]; CHANNELS],
        transport: &TransportInfo,
    ) {
        self.render_keyed(inputs, outputs, None, transport);
    }

    fn render_keyed(
        &mut self,
        inputs: [&[f32]; CHANNELS],
        outputs: [&mut [f32]; CHANNELS],
        sidechain: Option<[&[f32]; CHANNELS]>,
        _transport: &TransportInfo,
    ) {
        let [left_in, right_in] = inputs;
        let [left_out, right_out] = outputs;
        let count = self.bands.clamp(2, MAX_BANDS);
        let (attack, release) = (self.attack_coef, self.release_coef);
        for frame in 0..left_in.len() {
            let modulator = (left_in[frame] + right_in[frame]) * 0.5;
            let carrier = match (self.source == SOURCE_SIDECHAIN, sidechain) {
                (false, _) => self.carrier(),
                (true, Some([key_left, key_right])) => {
                    let at = |key: &[f32]| key.get(frame).copied().unwrap_or(0.0);
                    (at(key_left) + at(key_right)) * 0.5
                }
                (true, None) => 0.0,
            };
            // A non-finite key would poison every band's memory for good.
            let carrier = if carrier.is_finite() { carrier } else { 0.0 };
            let modulator = if modulator.is_finite() {
                modulator
            } else {
                0.0
            };
            let mut wet = 0.0;
            for band in self.filters.iter_mut().take(count) {
                let heard = band
                    .modulator
                    .iter_mut()
                    .fold(modulator, |sample, filter| filter.process(sample))
                    .abs();
                let coef = if heard > band.level { attack } else { release };
                band.level = flush_denormal(heard + coef * (band.level - heard));
                let shaped = band
                    .carrier
                    .iter_mut()
                    .fold(carrier, |sample, filter| filter.process(sample));
                wet += shaped * band.level;
            }
            let hiss = self
                .sibilance_filters
                .iter_mut()
                .fold(modulator, |sample, filter| filter.high(sample));
            let wet = (wet * self.makeup + hiss * SIBILANCE_GAIN * self.sibilance.peek(frame))
                * self.output.peek(frame);
            let mix = self.mix.peek(frame);
            left_out[frame] = left_in[frame] * (1.0 - mix) + wet * mix;
            right_out[frame] = right_in[frame] * (1.0 - mix) + wet * mix;
        }
        let frames = left_in.len();
        self.sibilance.advance(frames);
        self.output.advance(frames);
        self.mix.advance(frames);
        self.tap.set_count(count);
        for (index, band) in self.filters.iter().take(count).enumerate() {
            self.tap.set_band(index, band.centre, band.level);
        }
    }

    fn sidechain_input(&self) -> bool {
        true
    }

    /// Always true, so notes routed to the track reach the vocoder; only
    /// MIDI mode plays them.
    fn accepts_notes(&self) -> bool {
        true
    }

    fn note(&mut self, kind: &EventKind) {
        match kind {
            EventKind::NoteOn(note) if self.source == SOURCE_MIDI => {
                let offsets = self.chord();
                self.notes.press(note, offsets, &self.timing);
            }
            EventKind::NoteOn(_) => {}
            EventKind::NoteOff(note) => self.notes.release(note.key),
            EventKind::AllNotesOff => self.notes.release_all(),
            EventKind::NoteExpression(_) => {}
            EventKind::PitchBend { value, .. } => {
                self.notes.bend(*value);
                self.notes.retune(self.rate);
            }
            EventKind::Param { .. } => {}
        }
    }
}
