use super::*;
use crate::error::ComposeError;

fn key(root: &str, scale: ScaleKind) -> Key {
    Key::new(root.parse().unwrap(), scale)
}

#[test]
fn scale_membership() {
    let c = key("C", ScaleKind::Major);
    assert_eq!(c.keys_in(60, 72), [60, 62, 64, 65, 67, 69, 71, 72]);
    assert!(!c.contains(61));
    let a = key("A", ScaleKind::Blues);
    let names: Vec<_> = a.pitches().into_iter().map(PitchClass::name).collect();
    assert_eq!(names, ["A", "C", "D", "D#", "E", "G"]);
    for kind in ScaleKind::ALL {
        let scale = key("F#", kind);
        assert!((0..=127).all(|note| scale.contains(scale.quantize(note))));
    }
}

#[test]
fn names_and_transpose() {
    assert_eq!(note_name(60), "C4");
    assert_eq!(note_name(0), "C-1");
    assert_eq!(parse_note("C4"), Ok(60));
    assert_eq!(parse_note("Bb3"), Ok(58));
    assert_eq!(parse_note("B#3"), Ok(60));
    assert_eq!(parse_note("Cb4"), Ok(59));
    assert!(parse_note("C").is_err());
    assert!(parse_note("C999999999").is_err());
    assert_eq!(transpose(60, -12), Ok(48));
    assert_eq!(transpose(120, 12), Err(ComposeError::KeyOutOfRange(132)));
}

#[test]
fn quantize_prefers_lower() {
    assert_eq!(key("C", ScaleKind::Major).quantize(61), 60);
}
