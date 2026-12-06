//! Identification data of a control module (service 0x22, ReadDataByIdentifier).

/// VW spare part number. ISO 14229 standard identifier.
pub const PART_NUMBER: u16 = 0xF187;
/// Application software version. ISO 14229 standard identifier.
pub const SOFTWARE_VERSION: u16 = 0xF189;
/// ECU hardware number. ISO 14229 standard identifier.
pub const HARDWARE_NUMBER: u16 = 0xF191;
/// ECU hardware version. VW-specific identifier.
pub const HARDWARE_VERSION: u16 = 0xF1A3;
/// System name, the component string scan tools show. ISO 14229 standard identifier.
pub const SYSTEM_NAME: u16 = 0xF197;
/// Name of the ODX data set that describes this module. ISO 14229 standard identifier.
pub const ODX_NAME: u16 = 0xF19E;
/// Vehicle identification number. ISO 14229 standard identifier.
pub const VIN: u16 = 0xF190;
/// Gateway only: installation list of the modules currently present. VW-specific.
pub const INSTALLATION_LIST: u16 = 0x2A26;

/// What a module says about itself. A field is `None` when the module does not
/// support that identifier or refused to answer.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct Identification {
    pub part_number: Option<String>,
    pub software_version: Option<String>,
    pub hardware_number: Option<String>,
    pub hardware_version: Option<String>,
    pub system_name: Option<String>,
    pub odx_name: Option<String>,
}

/// Text of an identification record: ASCII, padded with spaces or NULs. Any
/// byte that is not printable ASCII is shown as `?` instead of being guessed.
pub fn decode_text(raw: &[u8]) -> String {
    let text: String = raw
        .iter()
        .map(|&b| match b {
            0x20..=0x7E => char::from(b),
            0x00 => ' ',
            _ => '?',
        })
        .collect();
    text.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trims_space_and_nul_padding() {
        assert_eq!(decode_text(b"KOMBI        "), "KOMBI");
        assert_eq!(decode_text(b"EV_DashBoard\0\0"), "EV_DashBoard");
    }

    #[test]
    fn keeps_inner_spaces_and_marks_non_ascii() {
        assert_eq!(decode_text(b"J533  Gateway"), "J533  Gateway");
        assert_eq!(decode_text(&[b'A', 0xFF, b'B']), "A?B");
    }
}
