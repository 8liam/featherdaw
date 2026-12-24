//! Tools that let a client judge what it made without ears: pictures of the
//! sound, a check of the mix, single sounds played alone and a check of the
//! written notes. All of them only read the project.

mod audition;
mod check_mix;
mod check_notes;
mod config;
mod findings;
mod heard;
mod view_audio;

use super::registry::ToolRegistry;

pub use view_audio::image_paths;

/// Registers the listening tools.
pub fn register(registry: &mut ToolRegistry) {
    view_audio::register(registry);
    check_mix::register(registry);
    audition::register(registry);
    check_notes::register(registry);
}

/// Whether a word of `name` starts with one of `words`.
fn named(name: &str, words: &[&str]) -> bool {
    name.split(|c: char| !c.is_ascii_alphanumeric())
        .map(str::to_ascii_lowercase)
        .any(|word| words.iter().any(|start| word.starts_with(start)))
}
