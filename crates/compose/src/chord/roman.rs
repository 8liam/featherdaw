//! Roman numeral progressions such as `i-VI-III-VII`.

use crate::config::{FLAT, MAX_CHORDS, SHARP};
use crate::error::ComposeError;
use crate::theory::Key;

use super::config::{NUMERAL_LETTERS, NUMERALS, SEPARATORS, SUFFIXES};
use super::types::{Chord, ProgressionStep};

/// The chord for one numeral. The root is the key's degree, moved by any
/// leading `b` or `#`; the quality comes from letter case and suffix.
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
    let step = key.scale.degrees().get(degree).ok_or_else(invalid)?;
    Ok(Chord::new(
        key.root.transposed(i32::from(*step) + shift),
        quality,
    ))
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
