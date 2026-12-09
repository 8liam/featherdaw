//! Fixed-size C and UTF-16 strings from the VST3 API.

use std::ffi::c_char;

/// Text of a NUL-terminated `char8` array.
pub(crate) fn from_c(chars: &[c_char]) -> String {
    let bytes: Vec<u8> = chars
        .iter()
        .take_while(|&&c| c != 0)
        .map(|&c| c as u8)
        .collect();
    String::from_utf8_lossy(&bytes).trim().to_owned()
}

/// Text of a NUL-terminated UTF-16 array.
pub(crate) fn from_utf16(chars: &[u16]) -> String {
    let end = chars.iter().position(|&c| c == 0).unwrap_or(chars.len());
    String::from_utf16_lossy(&chars[..end]).trim().to_owned()
}

/// Writes `text` into a UTF-16 array, NUL-terminated and truncated to fit.
pub(crate) fn to_utf16(text: &str, out: &mut [u16]) {
    let Some(room) = out.len().checked_sub(1) else {
        return;
    };
    let mut written = 0;
    for (slot, unit) in out.iter_mut().zip(text.encode_utf16().take(room)) {
        *slot = unit;
        written += 1;
    }
    out[written] = 0;
}

/// A class id as 32 uppercase hex digits.
pub(crate) fn cid_hex(cid: &[c_char; 16]) -> String {
    cid.iter().map(|&b| format!("{:02X}", b as u8)).collect()
}

/// The class id written by `cid_hex`.
pub(crate) fn parse_cid(hex: &str) -> Option<[c_char; 16]> {
    if hex.len() != 32 {
        return None;
    }
    let mut cid = [0 as c_char; 16];
    for (index, slot) in cid.iter_mut().enumerate() {
        let byte = u8::from_str_radix(hex.get(index * 2..index * 2 + 2)?, 16).ok()?;
        *slot = byte as c_char;
    }
    Some(cid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn class_ids_round_trip() {
        let mut cid = [0 as c_char; 16];
        cid[0] = 0x12;
        cid[15] = 0xFF_u8 as c_char;
        let hex = cid_hex(&cid);
        assert_eq!(hex.len(), 32);
        assert_eq!(parse_cid(&hex), Some(cid));
        let mut wide = [1_u16; 4];
        to_utf16("hello", &mut wide);
        assert_eq!(from_utf16(&wide), "hel");
    }
}
