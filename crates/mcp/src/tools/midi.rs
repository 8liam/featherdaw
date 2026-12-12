//! MIDI files and controller links.

use studio_control::{Command, Query, RequestPayload, SessionCommand};

use super::registry::{Effect, ToolRegistry};
use super::variant::{VariantSpec, add_variants};
use crate::config::EDIT_CONVENTIONS;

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
        "Link a MIDI controller (CC 0 to 127, optionally on one MIDI channel 0 to 15) to a value, \
         like FL's right-click > Link to controller. Targets are the automation targets: channel \
         volume, pan or pitch, mixer volume or pan, a processor parameter, or tempo. The link is \
         saved with the project; moving the hardware control in the running app moves the value \
         across its whole range. A link on the same CC and channel is replaced. Learning from \
         hardware needs the app.",
        Effect::Edit,
    ),
    (
        "unlink_controller",
        "unlink_controller",
        "Remove the controller link on one CC (and MIDI channel, if the link has one).",
        Effect::Destructive,
    ),
];

const QUERIES: &[VariantSpec] = &[(
    "list_controller_links",
    "controller_links",
    "Every MIDI controller link of the project: CC, MIDI channel (null for any), target, and \
     whether the target still exists.",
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
    add_variants::<Command>(
        registry,
        "op",
        COMMANDS,
        EDIT_CONVENTIONS,
        RequestPayload::Command,
    );
    add_variants::<Query>(registry, "query", QUERIES, "", RequestPayload::Query);
    add_variants::<SessionCommand>(registry, "op", SESSION, "", RequestPayload::Session);
}
