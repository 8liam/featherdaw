//! Built-in processors. Each lives in its own folder and is listed once in
//! `factories`.

mod compressor;
mod delay;
mod dsp;
mod effect;
mod eq;
mod factory;
mod filter;
mod gate;
mod limiter;
mod segments;
mod synth;
#[cfg(test)]
mod test_support;

use std::sync::Arc;

use crate::registry::ProcessorFactory;

pub use compressor::COMPRESSOR_ID;
pub use delay::DELAY_ID;
pub use eq::EQ_ID;
pub use filter::FILTER_ID;
pub use gate::GATE_ID;
pub use limiter::LIMITER_ID;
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
    ]
}
