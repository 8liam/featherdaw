//! Pure analysis functions over mono `f32` samples and a sample rate.

mod classify;
mod envelope;
mod key;
mod level;
mod onset;
mod pitch;
mod spectral;
mod spectrum;
mod tempo;
mod types;

pub use classify::{classify, guess_playback};
pub use envelope::envelope_features;
pub(crate) use key::{chroma_peakiness, pearson};
pub use key::{chromagram, estimate_key};
pub use level::{duration_secs, integrated_loudness, peak_dbfs, rms_dbfs};
pub(crate) use level::{integrated_loudness_channels, to_db};
pub use onset::onset_analysis;
pub(crate) use onset::pick_peaks;
pub use pitch::{note_name, root_pitch};
pub use spectral::spectral_summary;
pub(crate) use spectrum::for_each_frame;
pub use tempo::estimate_tempo;
pub(crate) use types::FrameLayout;
pub use types::{EnvelopeFeatures, OnsetAnalysis};
