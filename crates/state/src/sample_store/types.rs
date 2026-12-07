//! Sample store types.

use std::collections::HashMap;
use std::sync::Arc;

use studio_core::{SampleId, SamplePool, WaveformPeaks};

/// Owns decoded audio and its peaks.
pub struct SampleStore {
    pub(crate) pool: SamplePool,
    pub(crate) peaks: HashMap<SampleId, Arc<WaveformPeaks>>,
}
