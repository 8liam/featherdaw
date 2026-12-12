//! A lock-free ring that carries live input to the audio thread.

mod ring;

pub use ring::{MonitorFeeder, RingMonitor, monitor_ring};

#[cfg(test)]
mod tests;
