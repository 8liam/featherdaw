//! Descant's editor: the shared settings, then one strip per voice. The live
//! pitches above them come from the controller.

use super::config::*;
use crate::config::HARMONY_VOICES;
use crate::layout::{LayoutSpec, LayoutWidth, SectionSpec};

fn voice(index: usize) -> SectionSpec {
    let prefix = voice_prefix(index);
    let field = |name: &str| format!("{prefix}{name}");
    SectionSpec::new(prefix.trim_end().to_owned())
        .prefix(prefix.clone())
        .enable(field(ON_NAME))
        .params([field(MODE_NAME), field(DEGREE_NAME), field(SEMITONES_NAME)])
        .params([
            field(LEVEL_NAME),
            field(PAN_NAME),
            field(DETUNE_NAME),
            field(DELAY_NAME),
        ])
        .params([field(KEEP_FORMANTS_NAME), field(FORMANT_NAME)])
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    let mut sections = vec![
        SectionSpec::new("Harmony").params([SOURCE_NAME, KEY_NAME, SCALE_NAME]),
        SectionSpec::new("Tuning").params([CORRECTION_NAME, GLIDE_NAME, REFERENCE_NAME]),
        SectionSpec::new("Output").params([LEAD_LEVEL_NAME, HARMONY_LEVEL_NAME]),
    ];
    sections.extend((0..HARMONY_VOICES).map(voice));
    LayoutSpec::new(LayoutWidth::Wide).tab("Main", sections)
}
