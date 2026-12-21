//! Scale labels for the piano roll menus. The scales live in `studio_core`.

pub(crate) use studio_core::{Scale, ScaleKind};

use super::config::{KEYS_PER_OCTAVE, NOTE_NAMES};

pub(crate) fn kind_label(kind: ScaleKind) -> &'static str {
    match kind {
        ScaleKind::Chromatic => "Chromatic (off)",
        ScaleKind::Major => "Major",
        ScaleKind::Minor => "Minor",
        ScaleKind::Dorian => "Dorian",
        ScaleKind::PentatonicMajor => "Pentatonic major",
        ScaleKind::PentatonicMinor => "Pentatonic minor",
        ScaleKind::HarmonicMinor => "Harmonic minor",
    }
}

pub(crate) fn label(scale: Scale) -> String {
    let root = NOTE_NAMES[usize::from(scale.root % KEYS_PER_OCTAVE)];
    if scale.active() {
        format!("{root} {}", kind_label(scale.kind))
    } else {
        kind_label(scale.kind).to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_name_root_only_when_active() {
        let c_major = Scale {
            root: 0,
            kind: ScaleKind::Major,
        };
        assert_eq!(label(c_major), "C Major");
        assert_eq!(label(Scale::default()), "Chromatic (off)");
    }
}
