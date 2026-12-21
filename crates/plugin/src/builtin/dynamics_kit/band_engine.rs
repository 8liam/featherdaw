//! Per-band compression or limiting after a Linkwitz-Riley split, with the
//! band audio delayed by a lookahead so the detectors see peaks early.

use super::config::{BAND_KNEE_DB, MAX_BANDS, MAX_CROSSOVERS};
use super::crossover::BandSplitter;
use crate::builtin::dsp::{DelayLine, SmoothedParam, db_to_lin, lin_to_db};
use crate::config::CHANNELS;

/// What one band does, in ready-to-use units.
#[derive(Debug, Clone, Copy)]
pub(in crate::builtin) struct BandSettings {
    /// Threshold in dBFS.
    pub(in crate::builtin) threshold_db: f32,
    /// Compression ratio, 1 or more. Ignored when `limit` is set.
    pub(in crate::builtin) ratio: f32,
    /// Attack coefficient per frame, from `time_coef`.
    pub(in crate::builtin) attack: f32,
    /// Release coefficient per frame, from `time_coef`.
    pub(in crate::builtin) release: f32,
    /// Linear gain after compression.
    pub(in crate::builtin) gain: f32,
    /// Infinite ratio with an instant attack.
    pub(in crate::builtin) limit: bool,
}

impl BandSettings {
    /// A band that passes audio unchanged.
    pub(in crate::builtin) const NEUTRAL: Self = Self {
        threshold_db: 0.0,
        ratio: 1.0,
        attack: 0.0,
        release: 0.0,
        gain: 1.0,
        limit: false,
    };

    /// Gain change in dB for a detector level in dB (soft-knee curve).
    #[inline]
    fn gain_db(&self, level: f32) -> f32 {
        let slope = if self.limit {
            -1.0
        } else {
            1.0 / self.ratio.max(1.0) - 1.0
        };
        let over = level - self.threshold_db;
        if 2.0 * over < -BAND_KNEE_DB {
            0.0
        } else if 2.0 * over.abs() <= BAND_KNEE_DB {
            let edge = over + BAND_KNEE_DB / 2.0;
            slope * edge * edge / (2.0 * BAND_KNEE_DB)
        } else {
            slope * over
        }
    }
}

/// Splits, compresses each band and sums. Allocate with `allocate`.
pub(in crate::builtin) struct BandEngine {
    splitter: BandSplitter,
    settings: [BandSettings; MAX_BANDS],
    makeup: [SmoothedParam; MAX_BANDS],
    envelope: [f32; MAX_BANDS],
    lookahead: usize,
    lines: [[DelayLine; CHANNELS]; MAX_BANDS],
    /// Most band gain reduction since the meter last read it, in dB.
    deepest_db: f32,
}

impl BandEngine {
    pub(in crate::builtin) fn new() -> Self {
        Self {
            splitter: BandSplitter::new(),
            settings: [BandSettings::NEUTRAL; MAX_BANDS],
            makeup: [SmoothedParam::new(1.0); MAX_BANDS],
            envelope: [0.0; MAX_BANDS],
            lookahead: 0,
            lines: Default::default(),
            deepest_db: 0.0,
        }
    }

    /// Room for lookaheads up to `max_frames`, ramps for `sample_rate`.
    /// Allocates and clears.
    pub(in crate::builtin) fn allocate(&mut self, max_frames: usize, sample_rate: f64) {
        for lines in &mut self.lines {
            lines
                .iter_mut()
                .for_each(|line| line.allocate(max_frames + 2));
        }
        for makeup in &mut self.makeup {
            makeup.set_rate(sample_rate);
            makeup.snap();
        }
        self.lookahead = self.lookahead.min(max_frames);
        self.reset();
    }

    /// Band count and crossover frequencies in Hz.
    pub(in crate::builtin) fn configure(
        &mut self,
        bands: usize,
        crossovers: &[f64; MAX_CROSSOVERS],
        sample_rate: f64,
    ) {
        self.splitter.configure(bands, crossovers, sample_rate);
    }

    /// Settings of band `index`; out-of-range indices are ignored.
    pub(in crate::builtin) fn set_band(&mut self, index: usize, settings: BandSettings) {
        if let (Some(slot), Some(makeup)) =
            (self.settings.get_mut(index), self.makeup.get_mut(index))
        {
            *slot = settings;
            makeup.set(settings.gain);
        }
    }

    /// Lookahead in frames, limited to the allocated room.
    pub(in crate::builtin) fn set_lookahead(&mut self, frames: usize) {
        let room = self.lines[0][0].capacity().saturating_sub(1);
        self.lookahead = frames.min(room);
    }

    /// Frames of delay.
    pub(in crate::builtin) fn latency(&self) -> usize {
        self.lookahead
    }

    pub(in crate::builtin) fn reset(&mut self) {
        self.splitter.reset();
        self.envelope = [0.0; MAX_BANDS];
        for lines in &mut self.lines {
            lines.iter_mut().for_each(DelayLine::clear);
        }
    }

    /// The most gain reduction in any band since the last call, in dB, for
    /// a meter. Band makeup is not counted.
    pub(in crate::builtin) fn take_reduction_db(&mut self) -> f32 {
        std::mem::take(&mut self.deepest_db)
    }

    /// Processes one stereo frame.
    #[inline]
    pub(in crate::builtin) fn process(&mut self, frame: [f32; CHANNELS]) -> [f32; CHANNELS] {
        let bands = self.splitter.bands();
        let mut split = [[0.0_f32; MAX_BANDS]; CHANNELS];
        for (channel, sample) in frame.into_iter().enumerate() {
            self.splitter.split(channel, sample, &mut split[channel]);
        }
        let mut out = [0.0_f32; CHANNELS];
        for band in 0..bands {
            let settings = self.settings[band];
            let level = split[0][band].abs().max(split[1][band].abs());
            let envelope = &mut self.envelope[band];
            let coef = if level > *envelope {
                if settings.limit { 0.0 } else { settings.attack }
            } else {
                settings.release
            };
            *envelope = level + (*envelope - level) * coef;
            let change_db = settings.gain_db(lin_to_db(*envelope));
            self.deepest_db = self.deepest_db.max(-change_db);
            let gain = db_to_lin(change_db) * self.makeup[band].peek(0);
            self.makeup[band].advance(1);
            for (channel, total) in out.iter_mut().enumerate() {
                let sample = split[channel][band];
                let delayed = if self.lookahead > 0 {
                    let line = &mut self.lines[band][channel];
                    line.push(sample);
                    line.read(self.lookahead + 1)
                } else {
                    sample
                };
                *total += delayed * gain;
            }
        }
        out
    }
}
