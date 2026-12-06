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
use axlescribe::scan::{ScanOptions, scan};
use axlescribe::sim::{self, SimCar, SimEcu};
use axlescribe::vbus;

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

/// Every frame the tester transmitted during one scan of `car`.
async fn frames_sent(car: Vec<SimEcu>, options: ScanOptions) -> Vec<(u32, Vec<u8>)> {
    let (tester, car_end) = vbus::pair();
    let _car = SimCar::start(car_end, car).expect("simulated car starts");
    let sent = Sent::default();
    let spy = Spy {
        inner: tester,
        sent: sent.clone(),
    };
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
