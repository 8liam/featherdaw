//! Transport and selection tools; they need the running app.

use studio_control::{LiveCommand, RequestPayload};

use super::registry::{Effect, ToolRegistry};
use super::variant::{VariantSpec, add_variants};

const LIVE_NOTE: &str = " Live mode only: fails with live_only when no app is running.";

const LIVE: &[VariantSpec] = &[
    ("play", "play", "Start playback in the app.", Effect::Edit),
    (
        "stop",
        "stop",
        "Stop playback and return to the start.",
        Effect::Edit,
    ),
    (
        "set_play_mode",
        "set_play_mode",
        "Loop the selected pattern or play the song.",
        Effect::Edit,
    ),
    (
        "set_position",
        "set_position",
        "Move the playhead, in ticks.",
        Effect::Edit,
    ),
    (
        "select_pattern",
        "select_pattern",
        "Show a pattern in the channel rack and piano roll.",
        Effect::Edit,
    ),
];

/// Registers the live tools.
pub fn register(registry: &mut ToolRegistry) {
    add_variants::<LiveCommand>(registry, "op", LIVE, LIVE_NOTE, RequestPayload::Live);
}
