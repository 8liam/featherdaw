//! Min and max pyramid.

use studio_core::{MinMax, PeakLevel, SampleBuffer, WaveformPeaks};

use crate::config::{
    MAX_OUTPUT_CHANNELS, PEAK_BASE_FRAMES_PER_BIN, PEAK_LEVEL_FACTOR, PEAK_TOP_LEVEL_BINS,
};

type Bin = [MinMax; MAX_OUTPUT_CHANNELS];

/// Builds the peak pyramid of a buffer.
pub fn compute_peaks(buffer: &SampleBuffer) -> WaveformPeaks {
    let mut levels = vec![finest_level(buffer)];
    while let Some(previous) = levels.last()
        && previous.bins.len() > PEAK_TOP_LEVEL_BINS
    {
        levels.push(coarser_level(previous, usize::from(buffer.channels)));
    }
    WaveformPeaks {
        frames: buffer.frames,
        channels: buffer.channels,
        levels,
    }
}

fn finest_level(buffer: &SampleBuffer) -> PeakLevel {
    let width = PEAK_BASE_FRAMES_PER_BIN as usize;
    let mut bins = vec![Bin::default(); buffer.frames.div_ceil(width)];
    let channels = usize::from(buffer.channels).min(MAX_OUTPUT_CHANNELS);
    for channel in 0..channels {
        let start = channel * buffer.frames;
        let Some(plane) = buffer.data.get(start..start + buffer.frames) else {
            break;
        };
        for (bin, chunk) in bins.iter_mut().zip(plane.chunks(width)) {
            bin[channel] = range_of(chunk);
        }
    }
    PeakLevel {
        frames_per_bin: PEAK_BASE_FRAMES_PER_BIN,
        bins,
    }
}

fn range_of(samples: &[f32]) -> MinMax {
    let mut min = f32::INFINITY;
    let mut max = f32::NEG_INFINITY;
    for &sample in samples {
        min = if sample < min { sample } else { min };
        max = if sample > max { sample } else { max };
    }
    // A chunk of only NaN leaves the sentinels behind.
    if min > max {
        MinMax::default()
    } else {
        MinMax { min, max }
    }
}

fn coarser_level(finer: &PeakLevel, channels: usize) -> PeakLevel {
    let bins = finer
        .bins
        .chunks(PEAK_LEVEL_FACTOR as usize)
        .map(|group| {
            let mut merged = Bin::default();
            for (channel, slot) in merged.iter_mut().enumerate().take(channels) {
                let mut range = group[0][channel];
                for bin in &group[1..] {
                    range.min = range.min.min(bin[channel].min);
                    range.max = range.max.max(bin[channel].max);
                }
                *slot = range;
            }
            merged
        })
        .collect();
    PeakLevel {
        frames_per_bin: finer.frames_per_bin.saturating_mul(PEAK_LEVEL_FACTOR),
        bins,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ramp(frames: usize) -> SampleBuffer {
        let left = (0..frames).map(|frame| frame as f32);
        let right = (0..frames).map(|frame| -(frame as f32));
        SampleBuffer {
            sample_rate: 48_000,
            channels: 2,
            frames,
            data: left.chain(right).collect(),
        }
    }

    #[test]
    fn levels_get_four_times_coarser_until_small() {
        let peaks = compute_peaks(&ramp(100_000));
        let shape: Vec<_> = peaks
            .levels
            .iter()
            .map(|level| (level.frames_per_bin, level.bins.len()))
            .collect();
        assert_eq!(shape, [(64, 1563), (256, 391), (1024, 98)]);
    }

    #[test]
    fn every_bin_holds_the_true_extremes() {
        let frames = 100_000;
        for level in compute_peaks(&ramp(frames)).levels {
            let width = level.frames_per_bin as usize;
            for (index, bin) in level.bins.iter().enumerate() {
                let first = (index * width) as f32;
                let last = ((index + 1) * width).min(frames) as f32 - 1.0;
                assert_eq!(
                    bin[0],
                    MinMax {
                        min: first,
                        max: last
                    }
                );
                assert_eq!(
                    bin[1],
                    MinMax {
                        min: -last,
                        max: -first
                    }
                );
            }
        }
    }

    #[test]
    fn mono_leaves_the_second_channel_empty() {
        let buffer = SampleBuffer {
            sample_rate: 48_000,
            channels: 1,
            frames: 3,
            data: vec![0.5, -0.5, 0.25].into_boxed_slice(),
        };
        let peaks = compute_peaks(&buffer);
        assert_eq!(peaks.levels.len(), 1);
        assert_eq!(
            peaks.levels[0].bins[0][0],
            MinMax {
                min: -0.5,
                max: 0.5
            }
        );
        assert_eq!(peaks.levels[0].bins[0][1], MinMax::default());
    }

    #[test]
    fn empty_buffer_has_one_empty_level() {
        let peaks = compute_peaks(&ramp(0));
        assert_eq!(peaks.levels.len(), 1);
        assert!(peaks.levels[0].bins.is_empty());
    }
}
