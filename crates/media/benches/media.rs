//! Decode, peak and time stretch benchmarks.

use std::error::Error;
use std::path::Path;

use criterion::Criterion;
use studio_core::SampleBuffer;
use studio_media::{PeakCache, compute_peaks, decode_file, time_stretch};

const SOURCE_RATE: u32 = 44_100;
const TARGET_RATE: u32 = 48_000;
const DECODE_SECONDS: u32 = 10;
const PEAK_SECONDS: usize = 300;
const STRETCH_SECONDS: usize = 8;
const STRETCH_RATIO: f64 = 1.25;

fn write_wav(path: &Path) -> Result<(), hound::Error> {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: SOURCE_RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec)?;
    for index in 0..SOURCE_RATE * DECODE_SECONDS * 2 {
        writer.write_sample(((index * 7919) % 20_000) as i16 - 10_000)?;
    }
    writer.finalize()
}

fn stereo_buffer(seconds: usize) -> SampleBuffer {
    let frames = TARGET_RATE as usize * seconds;
    SampleBuffer {
        sample_rate: TARGET_RATE,
        channels: 2,
        frames,
        data: (0..frames * 2)
            .map(|index| ((index % 997) as f32 / 997.0) - 0.5)
            .collect(),
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut criterion = Criterion::default().sample_size(20).configure_from_args();
    // TMPDIR points at the external volume during development.
    let dir = tempfile::tempdir()?;
    let wav = dir.path().join("ten_seconds.wav");
    write_wav(&wav)?;
    decode_file(&wav, TARGET_RATE)?;
    criterion.bench_function("decode_resample_10s_stereo", |b| {
        b.iter(|| decode_file(&wav, TARGET_RATE))
    });

    let buffer = stereo_buffer(PEAK_SECONDS);
    criterion.bench_function("peaks_5min_stereo", |b| b.iter(|| compute_peaks(&buffer)));

    // Uses FEATHERDAW_CACHE_DIR; the key is the temp file, so each run adds one entry.
    let cache = PeakCache::open()?;
    cache.get_or_compute(&wav, &buffer)?;
    criterion.bench_function("peaks_cached_load_5min", |b| {
        b.iter(|| cache.get_or_compute(&wav, &buffer))
    });
    let clip = stereo_buffer(STRETCH_SECONDS);
    criterion.bench_function("stretch_8s_stereo", |b| {
        b.iter(|| time_stretch(&clip, STRETCH_RATIO))
    });
    criterion.final_summary();
    Ok(())
}
