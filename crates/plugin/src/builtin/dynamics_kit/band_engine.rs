//! Per-band compression or limiting after a Linkwitz-Riley split, with the
//! band audio delayed by a lookahead so the detectors see peaks early.

use super::config::{
    BAND_KNEE_DB, LIFT_FADE_DB, LIFT_FLOOR_DB, MAX_BANDS, MAX_CROSSOVERS, MAX_LIFT_DB,
};
use super::crossover::BandSplitter;
use crate::builtin::dsp::{DelayLine, SmoothedParam, db_to_lin, flush_denormal, lin_to_db};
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
    /// Width of the soft knee around both thresholds, in dB.
    pub(in crate::builtin) knee_db: f32,
    /// How far a level under `up_threshold_db` is lifted toward it: 0 not
    /// at all, 1 all the way.
    pub(in crate::builtin) upward: f32,
    /// Upward threshold in dBFS. One above `threshold_db` acts as if equal.
    pub(in crate::builtin) up_threshold_db: f32,
    /// Heard. The caller clears it on every band but the soloed ones.
    pub(in crate::builtin) audible: bool,
    /// Passes the band without compression or gain.
    pub(in crate::builtin) bypass: bool,
}

/// Gain change in dB of a soft knee `knee` dB wide for a level `over` dB past
/// its threshold, falling or rising by `slope` per dB beyond the knee.
#[inline]
fn soft_change(over: f32, slope: f32, knee: f32) -> f32 {
    if 2.0 * over < -knee {
        0.0
    } else if knee > 0.0 && 2.0 * over.abs() <= knee {
        let edge = over + knee / 2.0;
        slope * edge * edge / (2.0 * knee)
    } else {
        slope * over
    }
}

/// An upward stage's `lift` in dB for a detector `level` in dBFS, held to the
/// most a band is lifted and faded out near silence.
#[inline]
pub(in crate::builtin) fn limit_lift(lift: f32, level: f32) -> f32 {
    let fade = ((level - (LIFT_FLOOR_DB - LIFT_FADE_DB)) / LIFT_FADE_DB).clamp(0.0, 1.0);
    lift.min(MAX_LIFT_DB) * fade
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
        knee_db: BAND_KNEE_DB,
        upward: 0.0,
        up_threshold_db: 0.0,
        audible: true,
        bypass: false,
    };

    /// Gain change in dB for a detector level in dB: a cut above the
    /// threshold and a lift below the upward one, without the band's gain.
    #[inline]
    pub(in crate::builtin) fn gain_db(&self, level: f32) -> f32 {
        let slope = if self.limit {
            -1.0
        } else {
            1.0 / self.ratio.max(1.0) - 1.0
        };
        let cut = soft_change(level - self.threshold_db, slope, self.knee_db);
        if self.upward <= 0.0 {
            return cut;
        }
        // An upward threshold above the downward one would contradict it.
        let under = self.up_threshold_db.min(self.threshold_db) - level;
        cut + limit_lift(soft_change(under, self.upward, self.knee_db), level)
    }
}

/// One frame summed from its bands. Both sums went through the crossovers and
/// the lookahead, so blending them does not comb filter.
#[derive(Debug, Clone, Copy)]
pub(in crate::builtin) struct BandSums {
    /// The audible bands before compression and gain.
    pub(in crate::builtin) dry: [f32; CHANNELS],
    /// The audible bands after them.
    pub(in crate::builtin) wet: [f32; CHANNELS],
}

/// Splits, compresses each band and sums. Allocate with `allocate`.
pub(in crate::builtin) struct BandEngine {
    splitter: BandSplitter,
    /// Splits a sidechain signal for the detectors.
    key_splitter: BandSplitter,
    settings: [BandSettings; MAX_BANDS],
    makeup: [SmoothedParam; MAX_BANDS],
    /// 1 while a band is heard, 0 while another one is soloed.
    audible: [SmoothedParam; MAX_BANDS],
    /// 1 while a band works, 0 while it is bypassed.
    engaged: [SmoothedParam; MAX_BANDS],
    /// Whether `audible` or `engaged` is anything but a steady 1, so bands
    /// with neither solo nor bypass skip that work.
    gated: [bool; MAX_BANDS],
    envelope: [f32; MAX_BANDS],
    lookahead: usize,
    lines: [[DelayLine; CHANNELS]; MAX_BANDS],
    /// Each band's gain change in the last frame, in dB, without its makeup.
    change_db: [f32; MAX_BANDS],
    /// Most band gain reduction since the meter last read it, in dB.
    deepest_db: f32,
}

impl BandEngine {
    pub(in crate::builtin) fn new() -> Self {
        Self {
            splitter: BandSplitter::new(),
            key_splitter: BandSplitter::new(),
            settings: [BandSettings::NEUTRAL; MAX_BANDS],
            makeup: [SmoothedParam::new(1.0); MAX_BANDS],
            audible: [SmoothedParam::new(1.0); MAX_BANDS],
            engaged: [SmoothedParam::new(1.0); MAX_BANDS],
            gated: [false; MAX_BANDS],
            envelope: [0.0; MAX_BANDS],
            lookahead: 0,
            lines: Default::default(),
            change_db: [0.0; MAX_BANDS],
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
        let ramps = [&mut self.makeup, &mut self.audible, &mut self.engaged];
        for ramp in ramps.into_iter().flatten() {
            ramp.set_rate(sample_rate);
            ramp.snap();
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
        self.key_splitter.configure(bands, crossovers, sample_rate);
    }

    /// Settings of band `index`; out-of-range indices are ignored.
    pub(in crate::builtin) fn set_band(&mut self, index: usize, settings: BandSettings) {
        if let Some(slot) = self.settings.get_mut(index) {
            *slot = settings;
            self.makeup[index].set(settings.gain);
            self.audible[index].set(f32::from(u8::from(settings.audible)));
            self.engaged[index].set(f32::from(u8::from(!settings.bypass)));
            self.update_gate(index);
        }
    }

    fn update_gate(&mut self, band: usize) {
        self.gated[band] = [&self.audible[band], &self.engaged[band]]
            .into_iter()
            .any(|ramp| ramp.is_ramping() || ramp.current() != 1.0);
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
        self.key_splitter.reset();
        self.envelope = [0.0; MAX_BANDS];
        self.change_db = [0.0; MAX_BANDS];
        for lines in &mut self.lines {
            lines.iter_mut().for_each(DelayLine::clear);
        }
    }

    /// The most gain reduction in any band since the last call, in dB, for
    /// a meter. Band makeup is not counted.
    pub(in crate::builtin) fn take_reduction_db(&mut self) -> f32 {
        std::mem::take(&mut self.deepest_db)
    }

    /// The gain change of each band in use, in dB, for a meter per band.
    /// Below zero is a cut, above zero a lift; makeup is not counted.
    pub(in crate::builtin) fn changes_db(&self) -> &[f32] {
        &self.change_db[..self.splitter.bands()]
    }

    /// Processes one stereo frame.
    #[inline]
    pub(in crate::builtin) fn process(&mut self, frame: [f32; CHANNELS]) -> [f32; CHANNELS] {
        self.process_keyed(frame, None, 1.0).wet
    }

    /// Processes one stereo frame with every band's gain change scaled by
    /// `depth`. The detectors hear `key`, split into the same bands, or the
    /// frame itself without one. Always inlined, so `process` drops the dry sum
    /// and the key instead of paying for them on every frame.
    #[inline(always)]
    pub(in crate::builtin) fn process_keyed(
        &mut self,
        frame: [f32; CHANNELS],
        key: Option<[f32; CHANNELS]>,
        depth: f32,
    ) -> BandSums {
        let bands = self.splitter.bands();
        let mut split = [[0.0_f32; MAX_BANDS]; CHANNELS];
        for (channel, sample) in frame.into_iter().enumerate() {
            self.splitter.split(channel, sample, &mut split[channel]);
        }
        let keyed = key.map(|key| {
            let mut split = [[0.0_f32; MAX_BANDS]; CHANNELS];
            for (channel, sample) in key.into_iter().enumerate() {
                self.key_splitter
                    .split(channel, sample, &mut split[channel]);
            }
            split
        });
        let mut dry = [0.0_f32; CHANNELS];
        let mut wet = [0.0_f32; CHANNELS];
        for band in 0..bands {
            let settings = self.settings[band];
            let [left, right] = keyed.as_ref().unwrap_or(&split);
            let level = left[band].abs().max(right[band].abs());
            let envelope = &mut self.envelope[band];
            let coef = if level > *envelope {
                if settings.limit { 0.0 } else { settings.attack }
            } else {
                settings.release
            };
            *envelope = flush_denormal(level + (*envelope - level) * coef);
            let mut change_db = depth * settings.gain_db(lin_to_db(*envelope));
            let mut gain = db_to_lin(change_db) * self.makeup[band].peek(0);
            self.makeup[band].advance(1);
            let mut audible = 1.0;
            if self.gated[band] {
                audible = self.audible[band].peek(0);
                let engaged = self.engaged[band].peek(0);
                gain = gain * engaged + (1.0 - engaged);
                change_db *= engaged;
                self.audible[band].advance(1);
                self.engaged[band].advance(1);
                self.update_gate(band);
            }
            self.change_db[band] = change_db;
            self.deepest_db = self.deepest_db.max(-change_db);
            for channel in 0..CHANNELS {
                let sample = split[channel][band];
                let delayed = if self.lookahead > 0 {
                    let line = &mut self.lines[band][channel];
                    line.push(sample);
                    line.read(self.lookahead + 1)
                } else {
                    sample
                };
                let heard = delayed * audible;
                dry[channel] += heard;
                wet[channel] += heard * gain;
            }
        }
        BandSums { dry, wet }
    }
}
