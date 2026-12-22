//! Device output.

mod cpal_driver;
mod engine;
#[cfg(any(test, feature = "test-support"))]
pub mod fake;
mod signals;
#[cfg(test)]
mod tests;
mod types;

pub use cpal_driver::{CpalBackend, stream_event};
pub use engine::{AudioEngine, Started};
pub use signals::{StreamSignals, panic_message};
pub use types::{
    Connect, OutputBackend, OutputStream, StreamCallbacks, StreamEvent, StreamFault, StreamFormat,
};
