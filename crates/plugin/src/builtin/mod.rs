//! Built-in processors. Each lives in its own folder and is listed once in
//! `factories`.

mod delay;
mod drums;
mod factory;
mod fm;
mod instrument;
mod kick;
mod sampler;
mod segments;
mod synth;
mod triosc;

#[cfg(test)]
mod tests;

use std::sync::Arc;

use crate::registry::ProcessorFactory;

pub use delay::DELAY_ID;
pub use drums::DRUMS_ID;
pub use fm::FM_ID;
pub use kick::KICK_ID;
pub use sampler::SAMPLER_ID;
pub use synth::SYNTH_ID;
pub use triosc::TRIOSC_ID;

/// One factory per built-in processor, in menu order.
pub fn factories() -> Vec<Arc<dyn ProcessorFactory>> {
    vec![
        Arc::new(synth::factory()),
        Arc::new(triosc::factory()),
        Arc::new(kick::factory()),
        Arc::new(drums::factory()),
        Arc::new(sampler::factory()),
        Arc::new(fm::factory()),
        Arc::new(delay::factory()),
    ]
}
