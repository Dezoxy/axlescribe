//! Simulated control modules, so the scan can run and be tested without a car.
//!
//! Each module answers on its own request identifier through the same ISO-TP
//! implementation the scan uses, with request and response swapped. What a
//! module answers is decided by [`SimEcu::respond`], which does no I/O.
//!
//! Every value in [`demo_car`] is invented and says `SIM` where it can.

use std::sync::{Arc, Mutex};

use automotive::can::{AsyncCanAdapter, CanAdapter, Identifier};
use automotive::transports::isotp::{IsoTP, IsoTPConfig};
use automotive::{Error, Stream, StreamExt};
use tokio::task::JoinHandle;

use crate::ident;
use crate::modules::{self, GATEWAY_REQUEST_ID};
use crate::report::{SelectedModuleReport, SupportedCodesReport};

/// Status bits the simulated modules claim to support.
const STATUS_AVAILABILITY: u8 = 0xFF;
/// Byte real VW modules pad their frames with.
const ECU_PADDING: u8 = 0xAA;

const NRC_SERVICE_NOT_SUPPORTED: u8 = 0x11;
const NRC_SUB_FUNCTION_NOT_SUPPORTED: u8 = 0x12;
const NRC_INCORRECT_LENGTH: u8 = 0x13;
const NRC_REQUEST_OUT_OF_RANGE: u8 = 0x31;
const NRC_RESPONSE_PENDING: u8 = 0x78;
const NRC_SERVICE_NOT_IN_SESSION: u8 = 0x7F;

/// One simulated control module.
#[derive(Debug, Clone, Default)]
pub struct SimEcu {
    pub request_id: u32,
    /// Data it returns for ReadDataByIdentifier, by identifier.
    pub dids: Vec<(u16, Vec<u8>)>,
    /// Stored faults: three code bytes, one status byte.
    pub dtcs: Vec<[u8; 4]>,
    /// Answers a fault read with "response pending" first, as slow modules do.
    pub slow_fault_read: bool,
    /// Refuses a fault read until the extended session is opened.
    pub faults_need_extended_session: bool,
}

impl SimEcu {
    /// The answers to one request, in the order to send them. Empty when the
    /// module stays silent. `extended` is the module's session state.
    pub fn respond(&self, extended: &mut bool, request: &[u8]) -> Vec<Vec<u8>> {
        let Some((&sid, rest)) = request.split_first() else {
            return vec![];
        };
        match (sid, rest) {
            // TesterPresent, and its "do not answer" form.
            (0x3E, [0x00]) => vec![vec![0x7E, 0x00]],
            (0x3E, [0x80]) => vec![],
            // DiagnosticSessionControl: default and extended only.
            (0x10, [session @ (0x01 | 0x03)]) => {
                *extended = *session == 0x03;
                // P2 = 50 ms, P2* = 5 s, as MQB modules report.
                vec![vec![0x50, *session, 0x00, 0x32, 0x01, 0xF4]]
            }
            (0x10, [_]) => negative(sid, NRC_SUB_FUNCTION_NOT_SUPPORTED),
            // ReadDataByIdentifier, one identifier.
            (0x22, [hi, lo]) => {
                let did = u16::from_be_bytes([*hi, *lo]);
                match self.dids.iter().find(|(known, _)| *known == did) {
                    Some((_, data)) => {
                        let mut answer = vec![0x62, *hi, *lo];
                        answer.extend_from_slice(data);
                        vec![answer]
                    }
                    None => negative(sid, NRC_REQUEST_OUT_OF_RANGE),
                }
            }
            // ReadDTCInformation, reportDTCByStatusMask.
            (0x19, [0x02, mask]) => {
                if self.faults_need_extended_session && !*extended {
                    return negative(sid, NRC_SERVICE_NOT_IN_SESSION);
                }
                let mut answer = vec![0x59, 0x02, STATUS_AVAILABILITY];
                for record in self.dtcs.iter().filter(|r| r[3] & mask != 0) {
                    answer.extend_from_slice(record);
                }
                if self.slow_fault_read {
                    vec![vec![0x7F, sid, NRC_RESPONSE_PENDING], answer]
                } else {
                    vec![answer]
                }
            }
            (0x19, [sub_function, ..]) if *sub_function != 0x02 => {
                negative(sid, NRC_SUB_FUNCTION_NOT_SUPPORTED)
            }
            (0x3E | 0x10 | 0x22 | 0x19, _) => negative(sid, NRC_INCORRECT_LENGTH),
            _ => negative(sid, NRC_SERVICE_NOT_SUPPORTED),
        }
    }
}

fn negative(sid: u8, code: u8) -> Vec<Vec<u8>> {
    vec![vec![0x7F, sid, code]]
}

/// Simulated modules answering on one end of a bus. They stop when this is dropped.
pub struct SimCar {
    tasks: Vec<JoinHandle<()>>,
}

impl SimCar {
    /// Start the modules on `can`. Must be called inside a Tokio runtime.
    pub fn start(
        can: impl CanAdapter + Send + 'static,
        ecus: Vec<SimEcu>,
    ) -> automotive::Result<Self> {
        Self::start_shared(
            can,
            ecus.into_iter()
                .map(|ecu| Arc::new(Mutex::new(ecu)))
                .collect(),
        )
    }

    pub(crate) fn start_shared(
        can: impl CanAdapter + Send + 'static,
        ecus: Vec<Arc<Mutex<SimEcu>>>,
    ) -> automotive::Result<Self> {
        // Check every address before starting anything, so a bad one cannot
        // leave the modules before it running with nobody to stop them.
        let mut configs = Vec::with_capacity(ecus.len());
        for ecu in &ecus {
            let request_id = ecu.lock().expect("simulated ECU before serving").request_id;
            let answer_on = Identifier::standard(modules::response_id(request_id))?;
            let listen_on = Identifier::standard(request_id)?;
            let config = IsoTPConfig::builder(answer_on)
                .rx_id(listen_on)
                .padding(ECU_PADDING)
                .build()?;
            configs.push(config);
        }

        let can = Arc::new(AsyncCanAdapter::new(can));
        let mut tasks = Vec::with_capacity(ecus.len());
        for (ecu, config) in ecus.into_iter().zip(configs) {
            let transport = IsoTP::new_owned(can.clone(), config);
            // Subscribe here, before any request can be sent: frames that
            // arrive before the subscription are not replayed.
            let requests = transport.clone().into_recv();
            tasks.push(tokio::spawn(serve(ecu, transport, requests)));
        }
        Ok(Self { tasks })
    }
}

impl Drop for SimCar {
    fn drop(&mut self) {
        for task in &self.tasks {
            task.abort();
        }
    }
}

async fn serve(
    ecu: Arc<Mutex<SimEcu>>,
    transport: IsoTP<'static>,
    mut requests: impl Stream<Item = automotive::Result<Vec<u8>>> + Unpin,
) {
    let mut extended = false;
    while let Some(item) = requests.next().await {
        match item {
            Ok(request) => {
                let answers = match ecu.lock() {
                    Ok(ecu) => ecu.respond(&mut extended, &request),
                    Err(_) => break,
                };
                for answer in answers {
                    // The tester may have gone away mid-answer; keep serving.
                    let _ = transport.send(&answer).await;
                }
            }
            Err(Error::Disconnected) => break,
            // Idle timeouts and aborted reassemblies: nothing to answer.
            Err(_) => {}
        }
    }
}

/// An installation list (32 bytes) with the given node numbers set.
pub fn installation_list(nodes: &[u8]) -> Vec<u8> {
    let mut bitmap = vec![0u8; 32];
    for &node in nodes {
        bitmap[usize::from(node / 8)] |= 1 << (node % 8);
    }
    bitmap
}

fn identity(
    part: &str,
    software: &str,
    hardware_version: &str,
    name: &str,
    odx: &str,
) -> Vec<(u16, Vec<u8>)> {
    vec![
        (ident::PART_NUMBER, format!("{part:<11}").into_bytes()),
        (ident::SOFTWARE_VERSION, software.as_bytes().to_vec()),
        // Not the part number, so a scan that mixes the two up shows.
        (
            ident::HARDWARE_NUMBER,
            format!("{:<11}", part.replacen("SIM", "HW-", 1)).into_bytes(),
        ),
        (
            ident::HARDWARE_VERSION,
            hardware_version.as_bytes().to_vec(),
        ),
        (ident::SYSTEM_NAME, format!("{name:<13}").into_bytes()),
        (ident::ODX_NAME, odx.as_bytes().to_vec()),
    ]
}

/// Attach the independent synthetic code inventory to a selected demo read.
pub fn demo_supported_codes(read: SelectedModuleReport) -> SupportedCodesReport {
    const ENGINE_CODES: [[u8; 3]; 4] = [
        [0x03, 0x01, 0x00],
        [0x01, 0x71, 0x00],
        [0x04, 0x20, 0x00], // Stored with status excluded by the default scan.
        [0x03, 0x00, 0x00], // Supported but absent from the stored records.
    ];
    let codes = (read.address == "01").then_some(ENGINE_CODES.as_slice());
    SupportedCodesReport::new(read, codes)
}

/// A small invented car that exercises each path of the scan.
pub fn demo_car() -> Vec<SimEcu> {
    let mut gateway = SimEcu {
        request_id: GATEWAY_REQUEST_ID,
        dids: identity("SIM907530A", "0001", "001", "SIM GATEWAY", "EV_SimGateway"),
        ..SimEcu::default()
    };
    gateway.dids.push((
        ident::INSTALLATION_LIST,
        // 0x00: the broadcast address, set in a published list too. 0x46: climate
        // control, listed but not answering. 0x90: reached on 29-bit only.
        installation_list(&[0x00, 0x0E, 0x14, 0x15, 0x46, 0x76, 0x90]),
    ));

    let mut engine = SimEcu {
        request_id: 0x7E0,
        dids: identity("SIM906016A", "0002", "002", "SIM ENGINE", "EV_SimEngine"),
        dtcs: vec![
            [0x03, 0x01, 0x00, 0x09], // failing now and confirmed
            [0x01, 0x71, 0x00, 0x08], // confirmed, not failing now
            [0x04, 0x20, 0x00, 0x50], // only "test not completed" bits: not a fault
        ],
        ..SimEcu::default()
    };
    engine
        .dids
        .push((ident::VIN, b"WVWZZZSIM00000001".to_vec()));

    let central_electrics = SimEcu {
        request_id: 0x70E,
        dids: identity(
            "SIM937086A",
            "0003",
            "003",
            "SIM BCM",
            "EV_SimCentralElectrics",
        ),
        dtcs: vec![[0x90, 0x3E, 0x12, 0x08]],
        slow_fault_read: true,
        ..SimEcu::default()
    };

    let instrument_cluster = SimEcu {
        request_id: 0x714,
        dids: identity(
            "SIM920740A",
            "0004",
            "004",
            "SIM KOMBI",
            "EV_SimDashBoardMQB",
        ),
        ..SimEcu::default()
    };

    let mut airbag = SimEcu {
        request_id: 0x715,
        dids: identity("SIM959655A", "0005", "005", "", "EV_SimAirbag"),
        dtcs: vec![[0xB1, 0x00, 0x13, 0x08]],
        faults_need_extended_session: true,
        ..SimEcu::default()
    };
    // This one has no system name at all, as some real modules do.
    airbag.dids.retain(|(did, _)| *did != ident::SYSTEM_NAME);

    vec![
        gateway,
        engine,
        central_electrics,
        instrument_cluster,
        airbag,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ecu() -> SimEcu {
        SimEcu {
            request_id: 0x714,
            dids: vec![(0xF187, b"SIM".to_vec())],
            dtcs: vec![[0x03, 0x01, 0x00, 0x09], [0x04, 0x20, 0x00, 0x50]],
            ..SimEcu::default()
        }
    }

    fn one(ecu: &SimEcu, request: &[u8]) -> Vec<u8> {
        let mut answers = ecu.respond(&mut false, request);
        assert_eq!(answers.len(), 1, "request {request:02X?}");
        answers.remove(0)
    }

    #[test]
    fn tester_present_is_answered_unless_suppressed() {
        assert_eq!(one(&ecu(), &[0x3E, 0x00]), [0x7E, 0x00]);
        assert!(ecu().respond(&mut false, &[0x3E, 0x80]).is_empty());
    }

    #[test]
    fn reads_a_known_identifier_and_refuses_an_unknown_one() {
        assert_eq!(
            one(&ecu(), &[0x22, 0xF1, 0x87]),
            [0x62, 0xF1, 0x87, b'S', b'I', b'M']
        );
        assert_eq!(one(&ecu(), &[0x22, 0xF1, 0x90]), [0x7F, 0x22, 0x31]);
    }

    #[test]
    fn fault_read_applies_the_status_mask() {
        assert_eq!(
            one(&ecu(), &[0x19, 0x02, 0xAE]),
            [0x59, 0x02, 0xFF, 0x03, 0x01, 0x00, 0x09]
        );
        assert_eq!(one(&ecu(), &[0x19, 0x02, 0x40]).len(), 3 + 4);
    }

    #[test]
    fn slow_fault_read_says_pending_first() {
        let slow = SimEcu {
            slow_fault_read: true,
            ..ecu()
        };
        let answers = slow.respond(&mut false, &[0x19, 0x02, 0xAE]);
        assert_eq!(answers[0], [0x7F, 0x19, 0x78]);
        assert_eq!(answers[1][..3], [0x59, 0x02, 0xFF]);
    }

    #[test]
    fn session_gate_opens_after_extended_session() {
        let gated = SimEcu {
            faults_need_extended_session: true,
            ..ecu()
        };
        let mut extended = false;
        assert_eq!(
            gated.respond(&mut extended, &[0x19, 0x02, 0xAE]),
            [[0x7F, 0x19, 0x7F]]
        );
        assert_eq!(
            gated.respond(&mut extended, &[0x10, 0x03]),
            [[0x50, 0x03, 0x00, 0x32, 0x01, 0xF4]]
        );
        assert!(extended);
        assert_eq!(
            gated.respond(&mut extended, &[0x19, 0x02, 0xAE])[0][0],
            0x59
        );
    }

    #[test]
    fn malformed_and_unknown_requests_get_the_right_refusal() {
        assert!(ecu().respond(&mut false, &[]).is_empty());
        assert_eq!(one(&ecu(), &[0x22, 0xF1]), [0x7F, 0x22, 0x13]);
        assert_eq!(one(&ecu(), &[0x19, 0x0A]), [0x7F, 0x19, 0x12]);
        assert_eq!(one(&ecu(), &[0x10, 0x02]), [0x7F, 0x10, 0x12]);
        assert_eq!(one(&ecu(), &[0x2E, 0xF1, 0x90, 0x00]), [0x7F, 0x2E, 0x11]);
    }

    #[test]
    fn installation_list_round_trips_through_the_decoder() {
        let nodes = [0x00, 0x0E, 0x76, 0xFF];
        let bitmap = installation_list(&nodes);
        assert_eq!(bitmap.len(), 32);
        assert_eq!(modules::nodes_in_installation_list(&bitmap), nodes);
    }
}
