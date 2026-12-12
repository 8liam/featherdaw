//! Atlas: a preset-based multisample instrument. Each of four layers plays a
//! patch: an SFZ or SF2 file from the user's library, or an original built-in
//! patch generated in memory. Layers have their own volume, pan, transpose,
//! key range, ADSR and filter; chorus, delay and reverb follow. The blob saves
//! the layer patches as JSON; files are read and decoded in factory creation,
//! on the UI thread, never on the audio thread.

mod layout;
pub(super) use layout::layout;
#[allow(clippy::module_inception)]
mod atlas;
mod builtin_patches;
mod config;
mod fx;
mod load;
mod params;
mod patch;
mod sf2;
mod sfz;
mod state;
mod voice;

#[cfg(test)]
mod tests;

use std::sync::Arc;

use super::factory::apply_params;
use super::instrument::{descriptors, info};
use crate::{
    Controller, ParamDescriptor, PluginError, ProcessorFactory, ProcessorInfo, ProcessorInstance,
    ProcessorState, StateBlob,
};

pub use config::{ATLAS_BUILTIN_PATCHES, ATLAS_ID, ATLAS_LAYERS, ATLAS_PATCH_EXTENSIONS};
pub use load::{sf2_presets, sfz_sample_files};
pub use state::{AtlasPatch, AtlasState};

/// Checks that `patch` names a built-in patch, or a readable SFZ file whose
/// samples exist, or an SF2 file that has the preset. Audio is not decoded.
pub fn check_atlas_patch(patch: &AtlasPatch) -> Result<(), PluginError> {
    load::check(patch)
}

pub(super) fn factory() -> impl ProcessorFactory {
    AtlasFactory(info(ATLAS_ID, config::NAME))
}

struct AtlasFactory(ProcessorInfo);

impl ProcessorFactory for AtlasFactory {
    fn info(&self) -> &ProcessorInfo {
        &self.0
    }

    fn create(&self, state: &ProcessorState) -> Result<ProcessorInstance, PluginError> {
        let layers = AtlasState::from_blob(&state.blob)?;
        let mut patches: [Option<Arc<patch::Patch>>; ATLAS_LAYERS] = Default::default();
        for (slot, layer) in patches.iter_mut().zip(&layers.layers) {
            if let Some(layer) = layer {
                *slot = Some(load::load(layer)?);
            }
        }
        let params = descriptors(&params::SPECS);
        let mut processor = atlas::Atlas::new(patches, fx::Fx::new()?);
        apply_params(&mut processor, &params, state);
        Ok(ProcessorInstance {
            processor: Box::new(processor),
            controller: Box::new(AtlasController {
                params,
                blob: state.blob.clone(),
            }),
        })
    }
}

struct AtlasController {
    params: Vec<ParamDescriptor>,
    blob: StateBlob,
}

impl Controller for AtlasController {
    fn params(&self) -> &[ParamDescriptor] {
        &self.params
    }

    fn save_blob(&mut self) -> Option<StateBlob> {
        Some(self.blob.clone())
    }
}
