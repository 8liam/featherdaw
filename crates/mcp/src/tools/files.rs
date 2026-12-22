//! Zipped project packages, templates and user presets.

use studio_control::{RequestPayload, SessionCommand};

use super::registry::{Effect, ToolRegistry};
use super::variant::{VariantSpec, add_variants};

const SESSION: &[VariantSpec] = &[
    (
        "export_package",
        "export_package",
        "Write the project plus every sample, audio clip, slicer loop, drum pad, wavetable, \
         convolver impulse and Atlas SFZ or SF2 patch it uses into one .zip, like FL's File > \
         Export > Zipped loop package. Paths inside are relative (samples/, impulses/, patches/), \
         so the unpacked folder opens anywhere; an SFZ patch keeps its sample layout. Files that \
         are not found are listed in missing and keep their old path; built-in pack sounds stay \
         pack references. Overwrites an existing file. Hosted plugin state is copied as is.",
        Effect::Edit,
    ),
    (
        "open_package",
        "open_package",
        "Unpack a .zip made by export_package (or any zip with one .osp file at its top level) \
         into dir, or into a folder named after the zip beside it, then open its project like \
         open_project. The folder must be missing or empty. Entries that would land outside the \
         folder, symbolic links and zips without exactly one top-level .osp are refused before \
         anything is written. Fails with unsaved changes; save first.",
        Effect::Destructive,
    ),
    (
        "import_flp",
        "import_flp",
        "Read an FL Studio .flp project into a new, untitled project, as opening a .flp in the \
         app does; save_project with a .osp path keeps it. Reads tempo, time signature, title, \
         channels (name, volume, pan, insert, sampler sample or generator), patterns (notes and \
         step-sequencer steps), playlist pattern and audio clips (FL 9 pattern blocks become one \
         track per pattern) and mixer inserts (name, volume, pan, routing, effect slots). Common \
         FL plugins become the nearest built-in (3x Osc to triosc, Sytrus to hexfm, Fruity \
         Reverb to reverb, Fruity Limiter to limiter and more) with default settings; others \
         stay as silent flp:<name> placeholders. Samples are looked for beside the .flp. \
         warnings lists what did not carry over; missing_samples the sample ids not found. \
         Plugin settings, automation clips and FL inserts above 32 are not imported. With \
         unsaved changes it fails unless discard_unsaved is true, which drops them.",
        Effect::Destructive,
    ),
    (
        "new_from_template",
        "new_from_template",
        "Replace the open project with a new, untitled one from a template, like FL's File > New \
         from template. Built-ins: empty (no channels or patterns; its 16 empty playlist \
         tracks stay as rows for clips), basic (default channels, limiter on the master), trap, house and hip_hop (drum synth and bass synth on inserts 1 and 2 with \
         effects, a one-bar beat in pattern 1 looped over 4 bars, EQ and limiter on the master). \
         User templates come from save_template; list_templates gives both. With unsaved changes \
         it fails unless discard_unsaved is true, which drops them.",
        Effect::Destructive,
    ),
    (
        "save_template",
        "save_template",
        "Save the open project as a user template, replacing one with the same name, like FL's \
         File > Save as template. The name is a file name: no slashes, colons or leading dot, at \
         most 64 characters. The project keeps its own file and unsaved state.",
        Effect::Edit,
    ),
    (
        "list_templates",
        "list_templates",
        "The built-in templates (id and menu name) and the user template names, for \
         new_from_template.",
        Effect::Read,
    ),
    (
        "save_preset",
        "save_preset",
        "Save a channel's or effect slot's current sound as a user preset with optional tags, \
         replacing one of the same name for its processor. Returns the .ospreset path for \
         load_preset.",
        Effect::Edit,
    ),
    (
        "edit_preset",
        "edit_preset",
        "Change a saved preset: change {action: rename, name} or {action: delete} for a user \
         .ospreset file, or {action: favourite, favourite} to star any preset.",
        Effect::Destructive,
    ),
];

/// Registers the package, template and user preset tools.
pub fn register(registry: &mut ToolRegistry) {
    add_variants::<SessionCommand>(registry, "op", SESSION, "", RequestPayload::Session);
}
