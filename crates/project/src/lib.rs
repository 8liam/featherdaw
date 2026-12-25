//! Undo history, the song compiler, project files, packages, templates
//! and app settings.

mod compile;
pub mod config;
mod controller;
mod error;
mod history;
mod io;
pub mod midi;
mod package;
mod presets;
mod processors;
mod settings;
mod templates;
mod types;

pub use compile::{
    PendingStretch, automation_current, automation_position, automation_scale, compile_song,
    pending_stretches, run_stretches, tempo_map,
};
pub use controller::{
    controller_edit, controller_plain, controller_position, link_current, link_edit, link_plain,
    link_scale, links_for, links_hearing,
};
pub use error::ProjectError;
pub use io::flp;
pub use io::flp::{FlpError, FlpImport, import_flp, import_flp_with_library, is_flp_file};
pub use io::{load_project, resolve_missing_samples, save_project};
pub use package::{PackageReport, export_package, unpack_package};
pub use presets::*;
pub use processors::{ProcessorHost, ProcessorSlots, compile_offline, compile_offline_hosted};
pub use settings::{load_settings, save_settings, update_settings};
pub use templates::*;
pub use types::*;
