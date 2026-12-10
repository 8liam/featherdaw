//! Pure analysis functions over mono `f32` samples and a sample rate.

mod classify;
mod envelope;
mod key;
mod level;
mod onset;
mod spectral;
mod spectrum;
mod tempo;

pub use classify::{classify, guess_playback};
pub use envelope::{EnvelopeFeatures, envelope_features};
pub use key::{chromagram, estimate_key};
pub use level::{duration_secs, integrated_loudness, peak_dbfs, rms_dbfs};
pub use onset::{OnsetAnalysis, onset_analysis};
pub use spectral::spectral_summary;
pub use tempo::estimate_tempo;
