//! Every tool the server offers.

mod audio;
mod bulk;
mod chain;
mod chop;
mod clip_tempo;
mod compose;
mod edit;
mod files;
mod library;
mod listen;
mod live;
mod locate;
mod midi;
pub(crate) mod mixassist;
mod pitch;
mod presets;
mod project;
mod readback;
pub(crate) mod reference;
mod registry;
mod render;
mod render_report;
mod variant;
mod vocal;

pub use listen::image_paths;
pub use registry::{
    Effect, ToolEntry, ToolRegistry, ToolResult, empty_schema, object_schema, parse, schema_of,
};
pub use variant::variant_schema;

use crate::extension;

/// The full tool table, built-in groups first, then extensions.
pub fn all_tools() -> ToolRegistry {
    let mut registry = ToolRegistry::default();
    project::register(&mut registry);
    library::register(&mut registry);
    compose::register(&mut registry);
    edit::register(&mut registry);
    chain::register(&mut registry);
    presets::register(&mut registry);
    bulk::register(&mut registry);
    render::register(&mut registry);
    render_report::register(&mut registry);
    listen::register(&mut registry);
    audio::register(&mut registry);
    chop::register(&mut registry);
    pitch::register(&mut registry);
    clip_tempo::register(&mut registry);
    midi::register(&mut registry);
    files::register(&mut registry);
    live::register(&mut registry);
    vocal::register(&mut registry);
    for provider in extension::registered() {
        tracing::debug!(provider = provider.name(), "registering extension tools");
        provider.register(&mut registry);
    }
    registry
}

#[cfg(test)]
mod tests;
