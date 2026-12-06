//! VW control-module addressing on MQB (UDS over ISO-TP, 11-bit identifiers).
//!
//! Collected from public sources (open-source tools and published traces), not
//! from a car of our own yet. Treat it as a starting table to be confirmed.

/// The CAN gateway (VW address 19): always present, and it knows what else is.
pub const GATEWAY_REQUEST_ID: u32 = 0x710;

/// A control module the tool has a name for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KnownModule {
    /// The two-digit address scan tools show, for example `19`.
    pub address: &'static str,
    pub name: &'static str,
    pub request_id: u32,
}

/// The address a scan tool shows is a label, not arithmetic: this is a lookup.
pub const KNOWN: &[KnownModule] = &[
    known("19", "CAN gateway", GATEWAY_REQUEST_ID),
    known("01", "Engine", 0x7E0),
    known("02", "Transmission", 0x7E1),
    known("03", "Brakes (ABS/ESC)", 0x713),
    known("08", "Climate control", 0x746),
    known("09", "Central electrics", 0x70E),
    known("13", "Adaptive cruise control", 0x757),
    known("15", "Airbag", 0x715),
    known("16", "Steering column electronics", 0x70C),
    known("17", "Instrument cluster", 0x714),
    known("22", "All-wheel drive", 0x70F),
    known("42", "Door electronics, driver", 0x74A),
    known("44", "Steering assist", 0x712),
    known("52", "Door electronics, passenger", 0x74B),
    known("5F", "Infotainment", 0x773),
    known("75", "Telematics", 0x767),
    known("A5", "Front camera", 0x74F),
];

const fn known(address: &'static str, name: &'static str, request_id: u32) -> KnownModule {
    KnownModule {
        address,
        name,
        request_id,
    }
}

pub fn lookup(request_id: u32) -> Option<&'static KnownModule> {
    KNOWN.iter().find(|m| m.request_id == request_id)
}

/// The identifier a module answers on. Engine and transmission sit in the
/// OBD-standard block (+8); every other VW module answers on request + 0x6A.
pub fn response_id(request_id: u32) -> u32 {
    if (0x7E0..=0x7E7).contains(&request_id) {
        request_id + 0x08
    } else {
        request_id + 0x6A
    }
}

/// Request identifier for a node number of the gateway's installation list.
///
/// `None` for node 0 (the broadcast address, never a module) and for nodes
/// this tool has no 11-bit identifier for: 0x7E and 0x7F, which would fall on
/// the answer identifiers of engine and transmission, and everything from
/// 0x80 up, which is probably reached on 29-bit identifiers (an assumption,
/// not confirmed).
pub fn request_id_for_node(node: u8) -> Option<u32> {
    match node {
        0x00 => None,
        0x01..=0x75 => Some(0x700 + u32::from(node)),
        0x76..=0x7D => Some(0x7E0 + u32::from(node - 0x76)),
        0x7E..=0xFF => None,
    }
}

/// Node numbers set in an installation list: 32 bytes, bit `n % 8` of byte
/// `n / 8` stands for node `n`.
pub fn nodes_in_installation_list(bitmap: &[u8]) -> Vec<u8> {
    (0..=u8::MAX)
        .filter(|node| {
            bitmap
                .get(usize::from(node / 8))
                .is_some_and(|byte| byte & (1 << (node % 8)) != 0)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn response_id_follows_the_two_blocks() {
        assert_eq!(response_id(0x710), 0x77A);
        assert_eq!(response_id(0x714), 0x77E);
        assert_eq!(response_id(0x7E0), 0x7E8);
        assert_eq!(response_id(0x7E1), 0x7E9);
    }

    #[test]
    fn node_numbers_map_to_request_ids() {
        assert_eq!(request_id_for_node(0x00), None);
        assert_eq!(request_id_for_node(0x10), Some(0x710));
        assert_eq!(request_id_for_node(0x75), Some(0x775));
        assert_eq!(request_id_for_node(0x76), Some(0x7E0));
        assert_eq!(request_id_for_node(0x77), Some(0x7E1));
        assert_eq!(request_id_for_node(0x7D), Some(0x7E7));
        assert_eq!(request_id_for_node(0x7E), None);
        assert_eq!(request_id_for_node(0x7F), None);
        assert_eq!(request_id_for_node(0x80), None);
    }

    #[test]
    fn every_node_with_a_request_id_has_an_11_bit_answer_id() {
        for node in 0..=u8::MAX {
            if let Some(request_id) = request_id_for_node(node) {
                assert!(response_id(request_id) <= 0x7FF, "node 0x{node:02X}");
            }
        }
    }

    #[test]
    fn installation_list_bits_are_counted_from_the_low_bit() {
        let mut bitmap = [0u8; 32];
        bitmap[0] = 0b0000_0001; // node 0x00
        bitmap[1] = 0b0100_0000; // node 0x0E
        bitmap[14] = 0b1100_0000; // nodes 0x76, 0x77
        assert_eq!(
            nodes_in_installation_list(&bitmap),
            vec![0x00, 0x0E, 0x76, 0x77]
        );
    }

    #[test]
    fn a_short_list_reads_as_far_as_it_goes() {
        assert_eq!(nodes_in_installation_list(&[0b0000_0010]), vec![0x01]);
    }

    #[test]
    fn known_table_has_no_duplicate_request_ids() {
        for (i, a) in KNOWN.iter().enumerate() {
            for b in &KNOWN[i + 1..] {
                assert_ne!(a.request_id, b.request_id, "{} and {}", a.name, b.name);
            }
        }
    }
}
