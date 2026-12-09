//! Four-character codes and the `type:subtype:manufacturer` id.

use super::config::{CODE_SEPARATOR, HEX_PREFIX};
use super::ffi::Description;

/// Text for a code: its four characters when printable, hex otherwise.
pub(crate) fn code_text(code: u32) -> String {
    let bytes = code.to_be_bytes();
    let printable = bytes
        .iter()
        .all(|&b| b.is_ascii_graphic() && char::from(b) != CODE_SEPARATOR);
    if printable {
        bytes.iter().map(|&b| char::from(b)).collect()
    } else {
        format!("{HEX_PREFIX}{code:08x}")
    }
}

/// The code written by `code_text`.
pub(crate) fn parse_code(text: &str) -> Option<u32> {
    if let Some(hex) = text.strip_prefix(HEX_PREFIX) {
        return u32::from_str_radix(hex, 16).ok();
    }
    let bytes: [u8; 4] = text.as_bytes().try_into().ok()?;
    Some(u32::from_be_bytes(bytes))
}

/// The format id of a component.
pub(crate) fn format_id(description: &Description) -> String {
    [
        description.component_type,
        description.component_sub_type,
        description.component_manufacturer,
    ]
    .map(code_text)
    .join(&CODE_SEPARATOR.to_string())
}

/// The description named by a format id.
pub(crate) fn parse_format_id(id: &str) -> Option<Description> {
    let mut parts = id.split(CODE_SEPARATOR).map(parse_code);
    let description = Description {
        component_type: parts.next()??,
        component_sub_type: parts.next()??,
        component_manufacturer: parts.next()??,
        component_flags: 0,
        component_flags_mask: 0,
    };
    parts.next().is_none().then_some(description)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_round_trip() {
        let description = Description {
            component_type: u32::from_be_bytes(*b"aufx"),
            component_sub_type: u32::from_be_bytes(*b"dely"),
            component_manufacturer: 0x0001_0203,
            component_flags: 0,
            component_flags_mask: 0,
        };
        let id = format_id(&description);
        assert_eq!(id, "aufx:dely:0x00010203");
        assert_eq!(parse_format_id(&id), Some(description));
        assert_eq!(parse_format_id("aufx:dely"), None);
    }
}
