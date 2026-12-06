//! UDS diagnostic trouble codes (ISO 14229-1, service 0x19).
//!
//! Pure data handling: no I/O, no dependency on the transport.

use std::fmt;

/// The eight status flags ISO 14229-1 attaches to every stored fault.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DtcStatus(pub u8);

impl DtcStatus {
    pub const TEST_FAILED: u8 = 0x01;
    pub const TEST_FAILED_THIS_CYCLE: u8 = 0x02;
    pub const PENDING: u8 = 0x04;
    pub const CONFIRMED: u8 = 0x08;
    pub const NOT_COMPLETED_SINCE_CLEAR: u8 = 0x10;
    pub const FAILED_SINCE_CLEAR: u8 = 0x20;
    pub const NOT_COMPLETED_THIS_CYCLE: u8 = 0x40;
    pub const WARNING_INDICATOR: u8 = 0x80;

    pub fn has(self, flag: u8) -> bool {
        self.0 & flag != 0
    }
}

/// What the report tells the reader about a fault.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DtcState {
    /// Failing right now.
    Active,
    /// Stored in memory but not failing right now.
    Stored,
    /// Seen, but not yet confirmed by the ECU.
    Pending,
    /// None of the above: the ECU listed it without any failure flag.
    Informational,
}

impl DtcState {
    pub fn as_str(self) -> &'static str {
        match self {
            DtcState::Active => "active",
            DtcState::Stored => "stored",
            DtcState::Pending => "pending",
            DtcState::Informational => "info",
        }
    }
}

/// Reduce the eight status flags to the single word shown in the report.
///
/// TODO: this is the policy decision of the tool, and the current rule is a
/// deliberately simple placeholder. Open questions: whether "failed this
/// drive cycle" (0x02) deserves a state of its own, which wins when pending
/// and confirmed are both set, and whether the warning lamp (0x80) should
/// show. The unit tests at the bottom of this file pin the behaviour, so
/// change them together with the rule.
pub fn classify(status: DtcStatus) -> DtcState {
    if status.has(DtcStatus::TEST_FAILED) {
        DtcState::Active
    } else if status.has(DtcStatus::CONFIRMED) {
        DtcState::Stored
    } else if status.has(DtcStatus::PENDING) {
        DtcState::Pending
    } else {
        DtcState::Informational
    }
}

/// One fault as reported by an ECU.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dtc {
    /// The three DTC bytes: two bytes of SAE J2012 code, one failure-type byte.
    pub code: [u8; 3],
    pub status: DtcStatus,
}

impl Dtc {
    /// The three bytes as one number. VW scan tools print this in decimal.
    pub fn number(&self) -> u32 {
        u32::from_be_bytes([0, self.code[0], self.code[1], self.code[2]])
    }

    /// SAE J2012 reading of the first two bytes, for example `U1123`.
    ///
    /// Only a rendering: some modules number their faults differently, and
    /// the fault text always comes from a per-module catalogue, not from this.
    pub fn sae(&self) -> String {
        sae_code(self.code[0], self.code[1])
    }

    /// The failure-type byte (ISO 15031-6 / SAE J2012-DA).
    pub fn failure_type(&self) -> u8 {
        self.code[2]
    }

    pub fn state(&self) -> DtcState {
        classify(self.status)
    }
}

pub(crate) fn sae_code(first: u8, second: u8) -> String {
    let system = match first >> 6 {
        0 => 'P',
        1 => 'C',
        2 => 'B',
        _ => 'U',
    };
    format!(
        "{system}{:X}{:X}{second:02X}",
        (first >> 4) & 0x3,
        first & 0xF
    )
}

/// Raw hex, decimal as VW tools print it, the SAE reading, then the state.
impl fmt::Display for Dtc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:06X} (dec {}, {}-{:02X}) [{}] status 0x{:02X}",
            self.number(),
            self.number(),
            self.sae(),
            self.failure_type(),
            self.state().as_str(),
            self.status.0
        )
    }
}

/// The record list was not a whole number of 4-byte records.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrailingBytes(pub usize);

impl fmt::Display for TrailingBytes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "DTC list has {} trailing byte(s)", self.0)
    }
}

impl std::error::Error for TrailingBytes {}

/// Parse the record part of a `reportDTCByStatusMask` response: a sequence of
/// 4-byte records (3 DTC bytes, 1 status byte). The caller strips the service
/// id, sub-function and availability mask first.
pub fn parse_records(records: &[u8]) -> Result<Vec<Dtc>, TrailingBytes> {
    let (whole, rest) = records.as_chunks::<4>();
    if !rest.is_empty() {
        return Err(TrailingBytes(rest.len()));
    }
    Ok(whole
        .iter()
        .map(|&[a, b, c, status]| Dtc {
            code: [a, b, c],
            status: DtcStatus(status),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dtc(code: [u8; 3], status: u8) -> Dtc {
        Dtc {
            code,
            status: DtcStatus(status),
        }
    }

    #[test]
    fn sae_text_covers_all_four_systems() {
        assert_eq!(dtc([0x03, 0x01, 0x00], 0).sae(), "P0301");
        assert_eq!(dtc([0x40, 0x35, 0x00], 0).sae(), "C0035");
        assert_eq!(dtc([0x90, 0x12, 0x00], 0).sae(), "B1012");
        assert_eq!(dtc([0xD1, 0x23, 0x00], 0).sae(), "U1123");
    }

    #[test]
    fn display_shows_hex_decimal_sae_state_and_raw_status() {
        assert_eq!(
            dtc([0x90, 0x3E, 0x12], 0x08).to_string(),
            "903E12 (dec 9453074, B103E-12) [stored] status 0x08"
        );
        assert_eq!(dtc([0x00, 0x01, 0x29], 0x09).number(), 297);
    }

    #[test]
    fn parses_whole_records() {
        let parsed = parse_records(&[0x03, 0x01, 0x00, 0x08, 0xD1, 0x23, 0x00, 0x09]).unwrap();
        assert_eq!(
            parsed,
            vec![dtc([0x03, 0x01, 0x00], 0x08), dtc([0xD1, 0x23, 0x00], 0x09)]
        );
    }

    #[test]
    fn empty_list_is_no_faults() {
        assert_eq!(parse_records(&[]).unwrap(), vec![]);
    }

    #[test]
    fn rejects_partial_record() {
        assert_eq!(
            parse_records(&[0x03, 0x01, 0x00, 0x08, 0xD1]),
            Err(TrailingBytes(1))
        );
    }

    // These pin the placeholder policy in `classify`.
    #[test]
    fn classify_placeholder_policy() {
        assert_eq!(classify(DtcStatus(0x09)), DtcState::Active);
        assert_eq!(classify(DtcStatus(0x08)), DtcState::Stored);
        assert_eq!(classify(DtcStatus(0x04)), DtcState::Pending);
        assert_eq!(classify(DtcStatus(0x50)), DtcState::Informational);
    }
}
