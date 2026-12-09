//! Built-in processors. Each lives in its own folder and is listed once in
//! `factories`.

mod delay;
mod dsp;
mod effect;
mod eq;
mod factory;
mod segments;
mod synth;
#[cfg(test)]
mod test_support;

use std::sync::Arc;

use crate::registry::ProcessorFactory;

pub use delay::DELAY_ID;
pub use eq::EQ_ID;
pub use synth::SYNTH_ID;

/// One factory per built-in processor, in menu order.
pub fn factories() -> Vec<Arc<dyn ProcessorFactory>> {
    vec![
        Arc::new(synth::factory()),
        Arc::new(delay::factory()),
        Arc::new(eq::factory()),
    ]
}
