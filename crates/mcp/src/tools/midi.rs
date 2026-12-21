//! MIDI files and controller links.

use studio_control::{Command, Query, RequestPayload, SessionCommand};

use super::registry::{Effect, ToolRegistry};
use super::variant::{VariantSpec, add_variants};

const COMMANDS: &[VariantSpec] = &[
    (
        "import_midi",
        "import_midi",
        "Import a Standard MIDI File (.mid, type 0 or 1) like FL's File > Import > MIDI file. \
         Without channel: one new instrument channel (openstudio.synth unless processor says \
         otherwise) per track, or per MIDI channel in type 0 files, all in a new pattern named \
         after the file, and the song takes the file's tempo and time signature. With channel \
         (and usually pattern): every note goes into that channel's piano roll; replace clears the \
         lane first. Times are rescaled to 96 ticks per quarter note. Returns the pattern, \
         channels and note count; the file's later tempo changes are not imported.",
        Effect::Edit,
    ),
    (
        "link_controller",
        "link_controller",
        "Link a MIDI control to a value or transport button, like FL's Link to controller and \
         its Remote control settings. Targets: the automation targets, mixer_send {track, to}, \
         transport_play, transport_stop, transport_record. Saved with the project; a link on \
         the same source, number and channel is replaced. In the running app moves are recorded \
         as automation while automation recording runs. feedback: true makes the running app \
         send the value back to the controller's MIDI output when it moves (automation, mouse, \
         these tools), so motorised faders and LED rings follow; off by default, not for \
         transport targets. Auto detect and global links need the app.",
        Effect::Edit,
    ),
    (
        "unlink_controller",
        "unlink_controller",
        "Remove the controller link on one control: cc and source (cc, note or pitch_bend; \
         default cc), and MIDI channel if the link has one.",
        Effect::Destructive,
    ),
];

const QUERIES: &[VariantSpec] = &[(
    "list_controller_links",
    "controller_links",
    "Every MIDI controller link of the project: source, CC or key, MIDI channel (null for any), \
     target, min, max, curve, pickup, encoder mode, feedback, and whether the target still \
     exists. \
     Global links kept in the app's settings are not listed.",
    Effect::Read,
)];

const SESSION: &[VariantSpec] = &[(
    "export_midi",
    "export_midi",
    "Write a Standard MIDI File (type 1, 96 PPQ, a tempo track with the tempo and time signature, \
     then one track per channel with notes) like FL's File > Export > MIDI file. Give pattern for \
     one pattern from its start; omit it for the playlist arrangement, where pattern clips loop \
     over their length and muted clips, tracks and notes are left out. Overwrites an existing \
     file.",
    Effect::Edit,
)];

/// Registers the MIDI tools.
pub fn register(registry: &mut ToolRegistry) {
    add_variants::<Command>(registry, "op", COMMANDS, "", RequestPayload::Command);
    add_variants::<Query>(registry, "query", QUERIES, "", RequestPayload::Query);
    add_variants::<SessionCommand>(registry, "op", SESSION, "", RequestPayload::Session);
}
