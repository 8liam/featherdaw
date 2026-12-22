//! Shared pieces of the sample-based kit instruments (Loop Slicer, Drum
//! Pads): grouped parameters, a one-shot playhead and blob-backed state.

mod bank;
mod playhead;

pub(super) use bank::{Bank, Field, same_default};
pub(super) use playhead::Playhead;

use std::path::Path;
use std::sync::Arc;

use super::sampler::sample::Sample;
use super::sampler::sample_blob;
use crate::{Controller, ParamDescriptor, StateBlob};

/// Fade applied when a voice is cut by another, in milliseconds.
pub(super) const CUT_FADE_MS: f64 = 5.0;

/// The saved reference for `path`: a `pack:/` reference inside the packs
/// root, otherwise the absolute path.
pub(super) fn reference(path: &Path) -> String {
    String::from_utf8_lossy(&sample_blob(path).0).into_owned()
}

/// Decodes the file a saved reference names. A missing or broken file gives
/// `None`, so one bad file leaves the rest of the kit playing. Runs during
/// factory creation, never on the audio thread.
pub(super) fn load(reference: &str) -> Option<Sample> {
    if reference.is_empty() {
        return None;
    }
    Sample::load(&StateBlob(reference.as_bytes().to_vec())).ok()
}

/// Left and right gains for `pan` from -1 to 1. Centre leaves both at 1.
pub(super) fn balance(pan: f64) -> [f64; 2] {
    let pan = pan.clamp(-1.0, 1.0);
    [(1.0 - pan).min(1.0), (1.0 + pan).min(1.0)]
}

/// Parameters plus a saved blob that never changes after creation. A new
/// blob arrives with a new instance.
pub(super) struct BlobController {
    pub params: Vec<ParamDescriptor>,
    pub blob: StateBlob,
    /// Peaks of the kit's one sample, if it plays a single one.
    pub overview: Option<Arc<[f32]>>,
}

impl Controller for BlobController {
    fn params(&self) -> &[ParamDescriptor] {
        &self.params
    }

    fn save_blob(&mut self) -> Option<StateBlob> {
        Some(self.blob.clone())
    }

    fn sample_overview(&self) -> Option<Arc<[f32]>> {
        self.overview.clone()
    }
}
