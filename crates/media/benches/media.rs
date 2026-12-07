//! Decode and peak benchmarks.

use criterion::{Criterion, criterion_group, criterion_main};
use studio_core::SampleBuffer;
use studio_media::compute_peaks;

fn peaks(c: &mut Criterion) {
    // STUB(A): benchmark decode, 5 minute peaks and cached load.
    let buffer = SampleBuffer {
        sample_rate: 48_000,
        channels: 2,
        frames: 48_000,
        data: vec![0.0; 96_000].into_boxed_slice(),
    };
    c.bench_function("peaks_1s_stereo", |b| b.iter(|| compute_peaks(&buffer)));
}

criterion_group!(benches, peaks);
criterion_main!(benches);
