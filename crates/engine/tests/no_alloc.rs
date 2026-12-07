//! The render path must not allocate.

use assert_no_alloc::{AllocDisabler, assert_no_alloc};
use studio_engine::Renderer;
use studio_engine::config::{DEFAULT_SAMPLE_RATE, MAX_BLOCK_FRAMES};

#[global_allocator]
static ALLOCATOR: AllocDisabler = AllocDisabler;

#[test]
fn render_does_not_allocate() {
    // STUB(A): render 60 s of a 32 channel song with commands mixed in.
    let (mut renderer, _handle) = Renderer::new(DEFAULT_SAMPLE_RATE, MAX_BLOCK_FRAMES);
    let mut block = vec![1.0_f32; MAX_BLOCK_FRAMES * 2];
    assert_no_alloc(|| renderer.render(&mut block));
    assert!(block.iter().all(|sample| *sample == 0.0));
}
