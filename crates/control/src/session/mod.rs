//! Headless session: one open project with its file, history and services.

mod audio_edit;
mod config;
mod files;
mod pitch_edit;
mod readout;
#[allow(clippy::module_inception)]
mod session;
mod specs;
mod types;

pub use audio_edit::{AudioEdit, AudioEditJob, edit_audio_file};
pub use files::{
    edit_preset, export_package, import_flp, list_templates, save_template, save_user_preset,
    template_project, unpack_package,
};
pub use pitch_edit::{PitchJob, PitchResult};
pub use readout::{amplitude_db, effect_meters_readout, visualizer_readout};
pub use session::{export_midi, new_project};
pub use types::{
    AudioEditOpSpec, AudioEditSpec, AudioPlaceSpec, BouncePatternSpec, ConsolidateSpec,
    FrameRangeSpec, IsolatePartSpec, LiveCommand, PitchEditSpec, PitchOpSpec, PitchSpec,
    RenderSpec, ResampleModeSpec, ResampleSourceSpec, ResampleSpec, Session, SessionCommand,
    StemSpec,
};

#[cfg(test)]
mod chain_tests;
#[cfg(test)]
mod tests;
