//! Building blocks shared by the mastering effects: a Linkwitz-Riley band
//! splitter, a band compressor engine, a lookahead brickwall limiter and
//! linear-phase oversampling.

mod band_engine;
mod config;
mod crossover;
mod oversampler;
mod peak_limiter;

#[cfg(test)]
pub(super) mod test_signals;
#[cfg(test)]
mod tests;

pub(super) use band_engine::{BandEngine, BandSettings, BandSums, limit_lift};
pub(super) use config::{BAND_KNEE_DB, MAX_BANDS, MAX_CROSSOVERS};
pub(super) use crossover::BandSplitter;
pub(super) use oversampler::{Factor, Oversampler};
pub(super) use peak_limiter::PeakLimiter;
