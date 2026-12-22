//! Roman numeral progressions such as `i-VI-III-VII`.

use crate::config::{FLAT, MAX_CHORDS, SHARP};
use crate::error::ComposeError;
use crate::theory::{Key, ScaleKind};

use super::config::{NUMERAL_LETTERS, NUMERALS, SEPARATORS, SUFFIXES};
use super::types::{Chord, ProgressionStep};

/// Semitones above the tonic of a scale degree moved by `shift`.
///
/// Without an accidental this is the key's own degree. Accidentals also name
/// the major scale's degree, as `bII` and `bVI` do in minor keys: a flat
/// lowers the higher of the two and a sharp raises the lower, so `bVI` and
/// `VI` agree in C minor and `#VII` is its leading tone.
fn degree_semitones(degree: usize, shift: i32, key: Key) -> Option<i32> {
    let own = i32::from(*key.scale.degrees().get(degree)?);
    let major = i32::from(*ScaleKind::Major.degrees().get(degree)?);
    Some(match shift {
        0 => own,
        1.. => own.min(major) + shift,
        _ => own.max(major) + shift,
    })
}

/// The chord for one numeral. The root is the degree `degree_semitones`
/// finds; the quality comes from letter case and suffix.
pub fn parse_numeral(numeral: &str, key: Key) -> Result<Chord, ComposeError> {
    let invalid = || ComposeError::InvalidNumeral(numeral.to_owned());
    let body = numeral.trim_start_matches([FLAT, SHARP]);
    let shift: i32 = numeral
        .chars()
        .take(numeral.len() - body.len())
        .map(|c| if c == SHARP { 1 } else { -1 })
        .sum();
    let end = body
        .find(|c| !NUMERAL_LETTERS.contains(&c))
        .unwrap_or(body.len());
    let (letters, suffix) = body.split_at(end);
    let upper = letters.chars().all(|c| c.is_ascii_uppercase());
    if !upper && !letters.chars().all(|c| c.is_ascii_lowercase()) {
        return Err(invalid());
    }
    let degree = NUMERALS
        .iter()
        .position(|name| name.eq_ignore_ascii_case(letters))
        .ok_or_else(invalid)?;
    let quality = SUFFIXES
        .iter()
        .find(|(text, ..)| *text == suffix)
        .and_then(|(_, major, minor)| if upper { *major } else { *minor })
        .ok_or_else(invalid)?;
    let semitones = degree_semitones(degree, shift, key).ok_or_else(invalid)?;
    Ok(Chord::new(key.root.transposed(semitones), quality))
}

/// Chords of numerals separated by `-`, `,`, `|` or spaces.
pub fn parse_progression(input: &str, key: Key) -> Result<Vec<ProgressionStep>, ComposeError> {
    let tokens: Vec<&str> = input
        .split(|c: char| c.is_whitespace() || SEPARATORS.contains(&c))
        .filter(|token| !token.is_empty())
        .collect();
    if tokens.is_empty() {
        return Err(ComposeError::EmptyProgression);
    }
    if tokens.len() > MAX_CHORDS {
        return Err(ComposeError::OutOfBounds {
            what: "chords",
            max: MAX_CHORDS as u64,
        });
    }
    tokens
        .into_iter()
        .map(|numeral| {
            let chord = parse_numeral(numeral, key)?;
            Ok(ProgressionStep {
                numeral: numeral.to_owned(),
                chord,
                name: chord.name(),
            })
        })
        .collect()
}
