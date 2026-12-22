//! Reads one slice: straight, or time-stretched with a small WSOLA. Every
//! slice fades out into its end and every cut fades out too, so neither
//! clicks.

use super::super::sample_kit::Playhead;
use super::super::sampler::sample::Sample;
use super::config::{
    EDGE_FADE_MS, STRETCH_CANDIDATES, STRETCH_GRAIN_MS, STRETCH_MATCH_POINTS,
    STRETCH_TOLERANCE_DIVISOR, STRETCH_UNITY,
};
use crate::config::CHANNELS;

/// What a slice plays: a region of the sample, how fast, and how stretched.
#[derive(Clone, Copy)]
pub(super) struct SliceSpan {
    /// First source frame.
    pub first: usize,
    /// First source frame after the slice.
    pub end: usize,
    /// Source frames per output frame; negative plays backwards.
    pub step: f64,
    /// Length against the unstretched slice, 1 for as recorded.
    pub stretch: f64,
    /// Fade into the slice's end in milliseconds, at least `EDGE_FADE_MS`.
    pub fade_out_ms: f64,
}

/// Position inside a slice, with its fades.
#[derive(Default)]
pub(super) struct SliceReader {
    source: Source,
    /// Output frames of the fade into the slice's end.
    edge: f64,
    /// 1 while playing; falls to 0 once the voice is cut.
    fade: f64,
    fade_step: f64,
}

enum Source {
    Straight(Playhead),
    Stretched(Stretcher),
}

impl Default for Source {
    fn default() -> Self {
        Self::Straight(Playhead::default())
    }
}

impl SliceReader {
    pub(super) fn start(span: SliceSpan, rate: f64) -> Self {
        let source = if (span.stretch - 1.0).abs() < STRETCH_UNITY {
            Source::Straight(Playhead::start(span.first, span.end, span.step))
        } else {
            Source::Stretched(Stretcher::new(span, rate))
        };
        Self {
            source,
            edge: (span.fade_out_ms.max(EDGE_FADE_MS) * 0.001 * rate).max(1.0),
            fade: 1.0,
            fade_step: 0.0,
        }
    }

    /// Fades the slice out over `frames` output frames.
    pub(super) fn cut(&mut self, frames: f64) {
        if self.fade_step == 0.0 {
            self.fade_step = 1.0 / frames.max(1.0);
        }
    }

    /// The next frame, or `None` once the slice or its cut fade has ended.
    pub(super) fn read(&mut self, sample: &Sample) -> Option<[f64; CHANNELS]> {
        if self.fade <= 0.0 {
            return None;
        }
        let (left, frame) = match &mut self.source {
            Source::Straight(head) => (head.remaining(sample), head.read(sample)?),
            Source::Stretched(stretcher) => (stretcher.remaining(), stretcher.read(sample)?),
        };
        let gain = self.fade * (left / self.edge).min(1.0);
        self.fade -= self.fade_step;
        Some(frame.map(|value| value * gain))
    }
}

/// Waveform similarity overlap-add over one slice. Two grains cross-fade
/// over each hop. The newer grain starts near where the slice should be by
/// now, shifted to where it best continues the older one, so the pitch stays
/// and the grains do not cancel. The first hop is the slice as recorded, so
/// its attack stays sharp and on time.
struct Stretcher {
    span: SliceSpan,
    /// Slice length in source frames.
    length: f64,
    /// Output frames per hop, half a grain.
    hop: usize,
    /// Output frames into the current hop.
    phase: usize,
    /// Output frames played, and how many there are.
    played: f64,
    total: f64,
    /// Source frames travelled at the start of the current hop, by the grain
    /// fading out and the grain fading in.
    grains: [f64; 2],
}

impl Stretcher {
    fn new(span: SliceSpan, rate: f64) -> Self {
        let length = span.end.saturating_sub(span.first) as f64;
        let speed = span.step.abs();
        Self {
            span,
            length,
            hop: ((STRETCH_GRAIN_MS * 0.001 * rate / 2.0) as usize).max(1),
            phase: 0,
            played: 0.0,
            total: length / speed * span.stretch,
            grains: [0.0; 2],
        }
    }

    fn remaining(&self) -> f64 {
        self.total - self.played
    }

    fn read(&mut self, sample: &Sample) -> Option<[f64; CHANNELS]> {
        if self.remaining() <= 0.0 {
            return None;
        }
        if self.phase == self.hop {
            self.next_grain(sample);
        }
        let speed = self.span.step.abs();
        let travelled = self.phase as f64 * speed;
        let [old, new] = self
            .grains
            .map(|start| self.frame(sample, start + travelled));
        let weight = self.phase as f64 / self.hop as f64;
        self.phase += 1;
        self.played += 1.0;
        Some(std::array::from_fn(|ch| {
            old[ch] + (new[ch] - old[ch]) * weight
        }))
    }

    /// Lets the newer grain play on as the older one and starts the next.
    fn next_grain(&mut self, sample: &Sample) {
        let speed = self.span.step.abs();
        let hop = self.hop as f64 * speed;
        let old = self.grains[1] + hop;
        // A grain lasts two hops; keep all of it inside the slice.
        let latest = (self.length - 2.0 * hop).max(0.0);
        let nominal = (self.played * speed / self.span.stretch).min(latest);
        let reach = (hop / STRETCH_TOLERANCE_DIVISOR).floor();
        let coarse = (2.0 * reach / STRETCH_CANDIDATES).max(1.0);
        let mut best = nominal;
        for (span, step) in [(reach, coarse), (coarse, 1.0)] {
            let (low, high) = ((best - span).max(0.0), (best + span).min(latest));
            let mut score = f64::NEG_INFINITY;
            let mut candidate = low;
            while candidate <= high {
                let found = self.likeness(sample, old, candidate);
                if found > score {
                    (best, score) = (candidate, found);
                }
                candidate += step;
            }
        }
        self.grains = [old, best];
        self.phase = 0;
    }

    /// How alike the hops from `a` and `b` are, -1 to 1 times the level of
    /// `a`, whichever is louder.
    fn likeness(&self, sample: &Sample, a: f64, b: f64) -> f64 {
        let speed = self.span.step.abs();
        let (mut product, mut energy) = (0.0, 0.0);
        for at in (0..self.hop).step_by((self.hop / STRETCH_MATCH_POINTS).max(1)) {
            let offset = at as f64 * speed;
            let mono = |start: f64| {
                self.index(start + offset)
                    .and_then(|index| sample.frames.get(index))
                    .map_or(0.0, |frame| f64::from(frame[0]) + f64::from(frame[1]))
            };
            let (x, y) = (mono(a), mono(b));
            product += x * y;
            energy += y * y;
        }
        if energy > 0.0 {
            product / energy.sqrt()
        } else {
            0.0
        }
    }

    /// The source frame `travelled` frames into the slice, in play order.
    fn index(&self, travelled: f64) -> Option<usize> {
        (travelled < self.length).then(|| self.position(travelled) as usize)
    }

    fn position(&self, travelled: f64) -> f64 {
        if self.span.step < 0.0 {
            (self.span.end as f64 - 1.0 - travelled).max(self.span.first as f64)
        } else {
            self.span.first as f64 + travelled
        }
    }

    /// The interpolated frame, silent past the slice's end.
    fn frame(&self, sample: &Sample, travelled: f64) -> [f64; CHANNELS] {
        let end = self.span.end.min(sample.frames.len());
        let position = self.position(travelled);
        let index = position as usize;
        if travelled >= self.length || index >= end {
            return [0.0; CHANNELS];
        }
        let next = (index + 1).min(end - 1);
        let fraction = position.fract();
        std::array::from_fn(|ch| {
            let a = f64::from(sample.frames[index][ch]);
            let b = f64::from(sample.frames[next][ch]);
            a + (b - a) * fraction
        })
    }
}
