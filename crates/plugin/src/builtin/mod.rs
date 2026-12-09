//! Built-in processors. Each lives in its own folder and is listed once in
//! `factories`.

mod chorus;
mod compressor;
mod delay;
mod distortion;
mod dsp;
mod effect;
mod eq;
mod factory;
mod filter;
mod flanger;
mod gate;
mod limiter;
mod phaser;
mod reverb;
mod segments;
mod stereo;
mod synth;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use crate::registry::ProcessorFactory;

pub use chorus::CHORUS_ID;
pub use compressor::COMPRESSOR_ID;
pub use delay::DELAY_ID;
pub use distortion::DISTORTION_ID;
pub use eq::EQ_ID;
pub use filter::FILTER_ID;
pub use flanger::FLANGER_ID;
pub use gate::GATE_ID;
pub use limiter::LIMITER_ID;
pub use phaser::PHASER_ID;
pub use reverb::REVERB_ID;
pub use stereo::STEREO_ID;
pub use synth::SYNTH_ID;

/// One factory per built-in processor, in menu order.
pub fn factories() -> Vec<Arc<dyn ProcessorFactory>> {
    vec![
        Arc::new(synth::factory()),
        Arc::new(delay::factory()),
        Arc::new(eq::factory()),
        Arc::new(compressor::factory()),
        Arc::new(limiter::factory()),
        Arc::new(gate::factory()),
        Arc::new(filter::factory()),
        Arc::new(distortion::factory()),
        Arc::new(chorus::factory()),
        Arc::new(flanger::factory()),
        Arc::new(phaser::factory()),
        Arc::new(reverb::factory()),
        Arc::new(stereo::factory()),
    ]
}
