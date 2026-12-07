//! Render cost benchmark.

use criterion::{Criterion, criterion_group, criterion_main};
use studio_engine::Renderer;
use studio_engine::config::{DEFAULT_BUFFER_FRAMES, DEFAULT_SAMPLE_RATE, MAX_BLOCK_FRAMES};

fn render(c: &mut Criterion) {
    // STUB(A): use 32 channels, 64 voices and 16 inserts.
    let (mut renderer, _handle) = Renderer::new(DEFAULT_SAMPLE_RATE, MAX_BLOCK_FRAMES);
    let mut block = vec![0.0_f32; DEFAULT_BUFFER_FRAMES as usize * 2];
    c.bench_function("render_256", |b| b.iter(|| renderer.render(&mut block)));
}

criterion_group!(benches, render);
criterion_main!(benches);
