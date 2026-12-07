//! An RGB color serialized as `#rrggbb`.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::config::{COLOR_HEX_DIGITS, COLOR_HEX_RADIX, COLOR_PREFIX, COLOR_RGB_MASK};

/// A `0xrrggbb` color.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Rgb(pub u32);

/// The text was not a `#rrggbb` color.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("expected a color like #1a2b3c, got {0:?}")]
pub struct ColorParseError(pub String);

impl fmt::Display for Rgb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{COLOR_PREFIX}{:0COLOR_HEX_DIGITS$x}",
            self.0 & COLOR_RGB_MASK
        )
    }
}

impl FromStr for Rgb {
    type Err = ColorParseError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        text.strip_prefix(COLOR_PREFIX)
            .filter(|hex| {
                hex.len() == COLOR_HEX_DIGITS && hex.bytes().all(|b| b.is_ascii_hexdigit())
            })
            .and_then(|hex| u32::from_str_radix(hex, COLOR_HEX_RADIX).ok())
            .map(Self)
            .ok_or_else(|| ColorParseError(text.to_owned()))
    }
}

impl TryFrom<String> for Rgb {
    type Error = ColorParseError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl From<Rgb> for String {
    fn from(color: Rgb) -> Self {
        color.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_as_hex_string() {
        let json = serde_json::to_string(&Rgb(0x00_0a_ff)).unwrap();
        assert_eq!(json, "\"#000aff\"");
        assert_eq!(serde_json::from_str::<Rgb>(&json).unwrap(), Rgb(0x000aff));
    }

    #[test]
    fn rejects_malformed_text() {
        for text in ["000000", "#12345", "#1234567", "#12345g", "#+12345", ""] {
            assert!(text.parse::<Rgb>().is_err(), "{text}");
        }
    }
}
