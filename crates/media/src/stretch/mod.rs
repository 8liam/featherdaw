//! Time stretching that keeps the pitch.

mod wsola;

pub use wsola::time_stretch;

#[cfg(test)]
mod tests;
