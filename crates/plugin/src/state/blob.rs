//! Base64 text form of `StateBlob` (RFC 4648, standard alphabet, padded).

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::types::StateBlob;

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const PAD: u8 = b'=';
const BITS_PER_CHAR: u32 = 6;
const CHAR_MASK: u32 = 0x3f;
const BYTES_PER_GROUP: usize = 3;
const CHARS_PER_GROUP: usize = 4;

fn encode(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len().div_ceil(BYTES_PER_GROUP) * CHARS_PER_GROUP);
    for group in bytes.chunks(BYTES_PER_GROUP) {
        let word = group.iter().enumerate().fold(0_u32, |word, (index, byte)| {
            word | u32::from(*byte) << (16 - 8 * index as u32)
        });
        for index in 0..CHARS_PER_GROUP {
            if index <= group.len() {
                let shift = BITS_PER_CHAR * (3 - index as u32);
                text.push(char::from(ALPHABET[((word >> shift) & CHAR_MASK) as usize]));
            } else {
                text.push(char::from(PAD));
            }
        }
    }
    text
}

fn decode(text: &str) -> Option<Vec<u8>> {
    let bytes = text.as_bytes();
    if !bytes.len().is_multiple_of(CHARS_PER_GROUP) {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / CHARS_PER_GROUP * BYTES_PER_GROUP);
    for group in bytes.chunks(CHARS_PER_GROUP) {
        let padding = group.iter().rev().take_while(|byte| **byte == PAD).count();
        if padding > 2 {
            return None;
        }
        let mut word = 0_u32;
        for (index, byte) in group[..CHARS_PER_GROUP - padding].iter().enumerate() {
            let value = ALPHABET.iter().position(|letter| letter == byte)? as u32;
            word |= value << (BITS_PER_CHAR * (3 - index as u32));
        }
        for index in 0..BYTES_PER_GROUP - padding {
            out.push((word >> (16 - 8 * index as u32)) as u8);
        }
    }
    Some(out)
}

impl Serialize for StateBlob {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&encode(&self.0))
    }
}

impl<'de> Deserialize<'de> for StateBlob {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        decode(&text)
            .map(StateBlob)
            .ok_or_else(|| D::Error::custom("state blob is not valid base64"))
    }
}

#[cfg(test)]
pub(super) fn round_trip(bytes: &[u8]) -> (String, Option<Vec<u8>>) {
    let text = encode(bytes);
    let back = decode(&text);
    (text, back)
}
