//! What a scan puts on the bus, frame by frame.
//!
//! The spy sits below the read-only guard, so it sees exactly what would
//! reach a car. Its own idea of "a read request" is written out here rather
//! than borrowed from the guard: the two have to agree independently.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use automotive::can::{CanAdapter, Frame};
use axlescribe::ident;
use axlescribe::modules;
use axlescribe::report::{ReadState, SelectedModuleOutcome};
use axlescribe::scan::{ScanOptions, list_modules, read_module, scan};
use axlescribe::sim::{self, SimCar, SimEcu};
use axlescribe::vbus::{self, VirtualCan};

type Sent = Arc<Mutex<Vec<(u32, Vec<u8>)>>>;

/// Passes frames on and keeps a copy of each one transmitted.
struct Spy<A> {
    inner: A,
    sent: Sent,
}

impl<A: CanAdapter> CanAdapter for Spy<A> {
    fn send(&mut self, frames: &mut VecDeque<Frame>) -> automotive::Result<()> {
        let mut sent = self.sent.lock().unwrap();
        for frame in frames.iter() {
            let id = frame.id().expect("a data frame").as_raw();
            sent.push((id, frame.data().to_vec()));
        }
        drop(sent);
        self.inner.send(frames)
    }

    fn recv(&mut self) -> automotive::Result<Vec<Frame>> {
        self.inner.recv()
    }
}

fn spy_car(car: Vec<SimEcu>) -> (Spy<VirtualCan>, SimCar, Sent) {
    let (tester, car_end) = vbus::pair();
    let car = SimCar::start(car_end, car).expect("simulated car starts");
    let sent = Sent::default();
    let spy = Spy {
        inner: tester,
        sent: sent.clone(),
    };
    (spy, car, sent)
}

/// Every frame the tester transmitted during one scan of `car`.
async fn frames_sent(car: Vec<SimEcu>, options: ScanOptions) -> Vec<(u32, Vec<u8>)> {
    let (spy, _car, sent) = spy_car(car);
    scan(spy, &options).await;
    sent.lock().unwrap().clone()
}

fn quick() -> ScanOptions {
    ScanOptions {
        probe_timeout: Duration::from_millis(150),
        ..ScanOptions::default()
    }
}

const READ_IDENTIFIERS: [u16; 8] = [
    ident::INSTALLATION_LIST,
    ident::PART_NUMBER,
    ident::SOFTWARE_VERSION,
    ident::HARDWARE_NUMBER,
    ident::HARDWARE_VERSION,
    ident::SYSTEM_NAME,
    ident::ODX_NAME,
    ident::VIN,
];

const P: u8 = 0x55;
const OPEN_EXTENDED_SESSION: [u8; 8] = [0x02, 0x10, 0x03, P, P, P, P, P];

fn is_read_request(data: &[u8]) -> bool {
    match data {
        // Flow control for a long answer.
        [0x30, 0x00, 0x00, P, P, P, P, P] => true,
        // TesterPresent.
        [0x02, 0x3E, 0x00, P, P, P, P, P] => true,
        // ReadDataByIdentifier, only the identifiers the scan knows.
        [0x03, 0x22, hi, lo, P, P, P, P] => {
            READ_IDENTIFIERS.contains(&u16::from_be_bytes([*hi, *lo]))
        }
        // ReadDTCInformation by status mask, with the default mask.
        [0x03, 0x19, 0x02, 0xAE, P, P, P, P] => true,
        _ => false,
    }
}

fn assert_all_reads(frames: &[(u32, Vec<u8>)]) {
    for (id, data) in frames {
        assert!(
            modules::lookup(*id).is_some(),
            "frame to an address the tool has no name for, 0x{id:03X}: {data:02X?}"
        );
        assert!(is_read_request(data), "frame to 0x{id:03X}: {data:02X?}");
    }
}

#[tokio::test]
async fn a_default_scan_transmits_nothing_but_its_read_requests() {
    let sent = frames_sent(sim::demo_car(), quick()).await;

    // Five modules, eight or nine requests each, plus flow controls.
    assert!(sent.len() > 40, "the spy saw {} frames", sent.len());
    assert_all_reads(&sent);
    assert!(
        !sent
            .iter()
            .any(|(_, data)| data[..] == OPEN_EXTENDED_SESSION)
    );
}

#[tokio::test]
async fn the_session_fallback_adds_one_request_to_the_one_module_that_asked() {
    let options = ScanOptions {
        extended_session_fallback: true,
        ..quick()
    };
    let sent = frames_sent(sim::demo_car(), options).await;

    let (session, rest): (Vec<_>, Vec<_>) = sent
        .into_iter()
        .partition(|(_, data)| data[..] == OPEN_EXTENDED_SESSION);
    let asked: Vec<u32> = session.iter().map(|(id, _)| *id).collect();
    assert_eq!(asked, [0x715]);
    assert_all_reads(&rest);
}

#[tokio::test]
async fn the_address_sweep_transmits_nothing_but_its_read_requests() {
    let mut car = sim::demo_car();
    for ecu in &mut car {
        ecu.dids.retain(|(did, _)| *did != ident::INSTALLATION_LIST);
    }
    let options = ScanOptions {
        probe_timeout: Duration::from_millis(60),
        ..ScanOptions::default()
    };
    let sent = frames_sent(car, options).await;

    // Every known address is probed once, whether or not anything is there.
    let probed = sent
        .iter()
        .filter(|(_, data)| data[..3] == [0x02, 0x3E, 0x00])
        .count();
    assert_eq!(probed, modules::KNOWN.len());
    assert_all_reads(&sent);
}

#[tokio::test]
async fn the_installation_list_preserves_nodes_without_probing_them() {
    let mut car = sim::demo_car();
    let gateway = car
        .iter_mut()
        .find(|ecu| ecu.request_id == modules::GATEWAY_REQUEST_ID)
        .unwrap();
    let (_, bitmap) = gateway
        .dids
        .iter_mut()
        .find(|(did, _)| *did == ident::INSTALLATION_LIST)
        .unwrap();
    *bitmap = sim::installation_list(&[0x00, 0x01, 0x46, 0x90]);
    let (spy, _car, sent) = spy_car(car);

    let result = list_modules(spy, &quick()).await;
    assert!(result.success(), "{result}");
    let json = serde_json::to_value(result).unwrap();
    let nodes = json["nodes"].as_array().unwrap();
    assert_eq!(nodes.len(), 3, "{json}");
    assert_eq!(nodes[0]["node"], 0x01);
    assert_eq!(nodes[0]["status"], "unknown");
    assert_eq!(nodes[0]["request_id"], 0x701);
    assert!(nodes[0]["address"].is_null());
    assert_eq!(nodes[1]["node"], 0x46);
    assert_eq!(nodes[1]["status"], "known");
    assert_eq!(nodes[1]["address"], "08");
    assert_eq!(nodes[2]["node"], 0x90);
    assert_eq!(nodes[2]["status"], "unsupported");
    assert!(nodes[2]["request_id"].is_null());

    let sent = sent.lock().unwrap();
    assert_eq!(sent.len(), 2, "{sent:?}");
    assert_eq!(sent[0], (0x710, vec![0x03, 0x22, 0x2A, 0x26, P, P, P, P]));
    assert_eq!(sent[1], (0x710, vec![0x30, 0x00, 0x00, P, P, P, P, P]));
}

#[tokio::test]
async fn a_missing_installation_list_is_distinct_from_an_empty_one() {
    for expected in ["unavailable", "available"] {
        let mut gateway = SimEcu {
            request_id: modules::GATEWAY_REQUEST_ID,
            ..SimEcu::default()
        };
        if expected == "available" {
            gateway
                .dids
                .push((ident::INSTALLATION_LIST, sim::installation_list(&[])));
        }
        let (spy, _car, sent) = spy_car(vec![gateway]);

        let result = list_modules(spy, &quick()).await;
        assert_eq!(result.success(), expected == "available", "{result}");
        let json = serde_json::to_value(result).unwrap();
        assert_eq!(json["outcome"], expected);
        if expected == "available" {
            assert!(json["nodes"].as_array().unwrap().is_empty(), "{json}");
        } else {
            assert!(json["reason"].as_str().is_some(), "{json}");
        }
        let sent = sent.lock().unwrap();
        assert_eq!(sent[0], (0x710, vec![0x03, 0x22, 0x2A, 0x26, P, P, P, P]));
        assert!(
            sent[1..]
                .iter()
                .all(|(id, data)| { *id == 0x710 && data == &[0x30, 0x00, 0x00, P, P, P, P, P] })
        );
    }
}

#[tokio::test]
async fn a_direct_read_only_talks_to_the_selected_controller() {
    for (address, outcome, expected_request_id) in [
        ("01", "complete", Some(0x7E0)),
        ("08", "no_response", Some(0x746)),
        ("15", "partial", Some(0x715)),
        ("FF", "unknown_address", None),
        ("0x7E0", "unknown_address", None),
    ] {
        let (spy, _car, sent) = spy_car(sim::demo_car());

        let result = read_module(spy, &quick(), address).await;
        assert_eq!(result.success(), outcome == "complete", "{result}");
        let json = serde_json::to_value(result).unwrap();
        assert_eq!(json["outcome"], outcome, "{address}: {json}");
        let sent = sent.lock().unwrap();
        let Some(request_id) = expected_request_id else {
            assert!(sent.is_empty(), "{address}: {sent:?}");
            continue;
        };
        assert_eq!(sent[0], (request_id, vec![0x02, 0x3E, 0x00, P, P, P, P, P]));
        assert!(
            sent.iter().all(|(id, data)| {
                *id == request_id && is_read_request(data) && data[..4] != [0x03, 0x22, 0x2A, 0x26]
            }),
            "{address}: {sent:?}"
        );
        if outcome == "no_response" {
            assert_eq!(sent.len(), 1, "{sent:?}");
        }
    }
}

#[tokio::test]
async fn an_opted_in_direct_read_only_extends_the_selected_controller_session() {
    let (spy, _car, sent) = spy_car(sim::demo_car());
    let options = ScanOptions {
        extended_session_fallback: true,
        ..quick()
    };
    let result = read_module(spy, &options, "15").await;

    assert!(result.success(), "{result}");
    let sent = sent.lock().unwrap();
    assert!(sent.iter().all(|(id, data)| {
        *id == 0x715 && (is_read_request(data) || data[..] == OPEN_EXTENDED_SESSION)
    }));
    assert_eq!(
        sent.iter()
            .filter(|(_, data)| data[..] == OPEN_EXTENDED_SESSION)
            .count(),
        1
    );
}

struct FailingTransmit(VirtualCan);

impl CanAdapter for FailingTransmit {
    fn send(&mut self, _: &mut VecDeque<Frame>) -> automotive::Result<()> {
        Err(std::io::Error::other("simulated adapter transmit failure").into())
    }

    fn recv(&mut self) -> automotive::Result<Vec<Frame>> {
        self.0.recv()
    }
}

#[tokio::test]
async fn a_direct_read_reports_transmit_failure_instead_of_module_silence() {
    let (tester, _peer) = vbus::pair();
    let result = read_module(FailingTransmit(tester), &quick(), "01").await;

    assert!(matches!(result.outcome, SelectedModuleOutcome::Failed));
    assert!(
        result
            .reasons
            .iter()
            .any(|reason| reason.contains("simulated adapter transmit failure")),
        "{result}"
    );
    let controller = result
        .controller
        .expect("a known address retains its controller");
    assert_eq!(controller.address.as_deref(), Some("01"));
    assert_eq!(controller.read, ReadState::Incomplete);
}
