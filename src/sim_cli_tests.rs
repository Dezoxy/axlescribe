use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use automotive::can::{CanAdapter, Frame};
use serde_json::Value;

use super::{ExitCode, ScanOptions, SimCar, run_simulation, sim, vbus};
use axlescribe::guard::ReadOnly;
use axlescribe::modules;

const AIRBAG: u32 = 0x715;
const CLUSTER: u32 = 0x714;

async fn run(adapter: impl CanAdapter + Send + 'static, json: bool) -> (ExitCode, String) {
    run_with_session_fallback(adapter, json, false).await
}

async fn run_with_session_fallback(
    adapter: impl CanAdapter + Send + 'static,
    json: bool,
    extended_session_fallback: bool,
) -> (ExitCode, String) {
    let options = scan_options(extended_session_fallback);
    let mut output = Vec::new();
    let status = run_simulation(adapter, &options, json, &mut output)
        .await
        .unwrap();
    (status, String::from_utf8(output).unwrap())
}

fn scan_options(extended_session_fallback: bool) -> ScanOptions {
    ScanOptions {
        extended_session_fallback,
        probe_timeout: Duration::from_millis(100),
        response_timeout: Duration::from_millis(300),
        ..ScanOptions::default()
    }
}

struct FrameSpy {
    bus: vbus::VirtualCan,
    sent: Arc<Mutex<Vec<Frame>>>,
}

impl CanAdapter for FrameSpy {
    fn send(&mut self, frames: &mut VecDeque<Frame>) -> automotive::Result<()> {
        self.sent.lock().unwrap().extend(frames.iter().cloned());
        self.bus.send(frames)
    }

    fn recv(&mut self) -> automotive::Result<Vec<Frame>> {
        self.bus.recv()
    }
}

#[tokio::test]
async fn stricter_transport_guard_refuses_the_airbag_session_before_transmission() {
    for json in [false, true] {
        let (bus, car_end) = vbus::pair();
        let _car = SimCar::start(car_end, sim::demo_car()).unwrap();
        let sent = Arc::new(Mutex::new(Vec::new()));
        // The scan opts into the session, while the adapter still forbids it.
        let adapter = ReadOnly::new(
            FrameSpy {
                bus,
                sent: Arc::clone(&sent),
            },
            false,
        );
        let (status, output) = run_with_session_fallback(adapter, json, true).await;

        // The refusal stops the adapter worker before the later engine probe.
        assert_eq!(status, ExitCode::FAILURE, "{output}");
        let denied = "read-only guard refused to transmit [02, 10, 03";
        if json {
            let report = report(&output);
            assert_eq!(report["complete"], false);
            let airbag = controller(&report, "15");
            assert_eq!(airbag["identification"]["part_number"], "SIM959655A");
            assert_eq!(airbag["faults"]["state"], "unknown");
            assert!(
                warnings(&report).iter().any(|warning| {
                    warning.starts_with("15 Airbag (0x715): session request:")
                        && warning.contains(denied)
                }),
                "{output}"
            );
        } else {
            assert!(
                output.lines().any(|line| {
                    line.trim_start()
                        .starts_with("faults       not read (session request:")
                        && line.contains(denied)
                }),
                "{output}"
            );
        }

        let sent = sent.lock().unwrap();
        assert!(sent.iter().any(|frame| {
            frame.id().is_some_and(|id| id.as_raw() == AIRBAG)
                && frame.data().starts_with(&[0x03, 0x19, 0x02])
        }));
        assert!(
            !sent
                .iter()
                .any(|frame| frame.data().starts_with(&[0x02, 0x10, 0x03]))
        );
    }
}

fn report(output: &str) -> Value {
    serde_json::from_str(output).unwrap()
}

fn controller<'a>(report: &'a Value, address: &str) -> &'a Value {
    report["controllers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|controller| controller["address"] == address)
        .unwrap()
}

fn warnings(report: &Value) -> Vec<&str> {
    report["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|warning| warning.as_str().unwrap())
        .collect()
}

#[tokio::test]
async fn gateway_timeout_falls_back_and_airbag_refusal_preserves_identification() {
    for json in [false, true] {
        let (tester, car_end) = vbus::pair();
        let ecus = sim::demo_car()
            .into_iter()
            .filter(|ecu| ecu.request_id == AIRBAG)
            .collect();
        let _car = SimCar::start(car_end, ecus).unwrap();
        let (status, output) = run(tester, json).await;

        assert_eq!(status, ExitCode::SUCCESS, "{output}");
        if json {
            let report = report(&output);
            assert_eq!(report["complete"], false);
            let airbag = controller(&report, "15");
            assert_eq!(airbag["read"], "responded");
            assert_eq!(airbag["identification"]["part_number"], "SIM959655A");
            assert_eq!(airbag["faults"]["state"], "unknown");
            let warnings = warnings(&report);
            assert!(warnings.contains(&"Gateway list unavailable: no answer"));
            assert!(warnings.iter().any(|warning| {
                warning.starts_with("15 Airbag") && warning.contains("needs the extended session")
            }));
        } else {
            assert!(output.contains("sweep of known addresses (gateway list not used: no answer)"));
            assert!(output.contains("SIM959655A"));
            assert!(output.contains("faults       not read (refused:"));
            assert!(output.contains("needs the extended session"));
        }
    }
}

/// Keep the cluster's probe reply and transmit echoes, dropping subsequent replies.
struct QuietAfterProbe(vbus::VirtualCan);

impl CanAdapter for QuietAfterProbe {
    fn send(&mut self, frames: &mut VecDeque<Frame>) -> automotive::Result<()> {
        self.0.send(frames)
    }

    fn recv(&mut self) -> automotive::Result<Vec<Frame>> {
        let mut frames = self.0.recv()?;
        frames.retain(|frame| {
            frame.loopback
                || frame.id().map(|id| id.as_raw()) != Some(modules::response_id(CLUSTER))
                || frame.data().starts_with(&[0x02, 0x7E, 0x00])
        });
        Ok(frames)
    }
}

#[tokio::test]
async fn timeout_after_probe_is_an_incomplete_controller_and_fails_the_command() {
    for json in [false, true] {
        let (tester, car_end) = vbus::pair();
        let ecus = sim::demo_car()
            .into_iter()
            .filter(|ecu| ecu.request_id == CLUSTER)
            .collect();
        let _car = SimCar::start(car_end, ecus).unwrap();
        let (status, output) = run(QuietAfterProbe(tester), json).await;

        assert_eq!(status, ExitCode::FAILURE, "{output}");
        if json {
            let report = report(&output);
            assert_eq!(report["complete"], false);
            assert_eq!(controller(&report, "17")["read"], "incomplete");
            assert!(warnings(&report).iter().any(|warning| {
                warning.starts_with("17 Instrument cluster") && warning.contains("Timeout")
            }));
        } else {
            assert!(output.contains("Scan failures:"));
            assert!(
                output.lines().any(|line| {
                    line.trim_start()
                        .starts_with("17 Instrument cluster (0x714):")
                        && line.contains("Timeout")
                }),
                "{output}"
            );
        }
    }
}

struct FailedTransmit(vbus::VirtualCan);

impl CanAdapter for FailedTransmit {
    fn send(&mut self, frames: &mut VecDeque<Frame>) -> automotive::Result<()> {
        // Let discovery finish, then fail the first controller probe.
        if frames
            .iter()
            .any(|frame| frame.data().starts_with(&[0x02, 0x3E, 0x00]))
        {
            return Err(std::io::Error::other("simulated adapter transmit failure").into());
        }
        self.0.send(frames)
    }

    fn recv(&mut self) -> automotive::Result<Vec<Frame>> {
        self.0.recv()
    }
}

#[tokio::test]
async fn transmit_error_reaches_the_report_and_fails_the_command() {
    for json in [false, true] {
        let (tester, car_end) = vbus::pair();
        let _car = SimCar::start(car_end, sim::demo_car()).unwrap();
        let (status, output) = run(FailedTransmit(tester), json).await;
        assert_eq!(status, ExitCode::FAILURE, "{output}");
        if json {
            let report = report(&output);
            assert_eq!(report["complete"], false);
            assert_eq!(controller(&report, "19")["read"], "incomplete");
            assert!(warnings(&report).iter().any(|warning| {
                warning.starts_with("19 CAN gateway")
                    && warning.contains("simulated adapter transmit failure")
            }));
        } else {
            assert!(
                output.lines().any(|line| {
                    line.trim_start().starts_with("19 CAN gateway")
                        && line.contains("simulated adapter transmit failure")
                }),
                "{output}"
            );
        }
    }
}

/// Drop only the confirmation for the selected request, leaving the virtual bus usable.
struct DropRequestEcho {
    bus: vbus::VirtualCan,
    request_id: u32,
    payload_prefix: &'static [u8],
}

impl CanAdapter for DropRequestEcho {
    fn send(&mut self, frames: &mut VecDeque<Frame>) -> automotive::Result<()> {
        self.bus.send(frames)
    }

    fn recv(&mut self) -> automotive::Result<Vec<Frame>> {
        let mut frames = self.bus.recv()?;
        frames.retain(|frame| {
            !(frame.loopback
                && frame.id().is_some_and(|id| id.as_raw() == self.request_id)
                && frame.data().starts_with(self.payload_prefix))
        });
        Ok(frames)
    }
}

fn engine_only_bus() -> (vbus::VirtualCan, SimCar) {
    let (tester, car_end) = vbus::pair();
    let ecus = sim::demo_car()
        .into_iter()
        .filter(|ecu| ecu.request_id == 0x7E0)
        .collect();
    (tester, SimCar::start(car_end, ecus).unwrap())
}

fn cluster_probe_without_echo(bus: vbus::VirtualCan) -> DropRequestEcho {
    DropRequestEcho {
        bus,
        request_id: CLUSTER,
        payload_prefix: &[0x02, 0x3E, 0x00],
    }
}

#[tokio::test]
async fn selected_module_distinguishes_unconfirmed_transmit_from_silence() {
    for (drop_echo, outcome, read, reason) in [
        (
            false,
            "no_response",
            "unreachable",
            "no answer to the probe",
        ),
        (
            true,
            "failed",
            "incomplete",
            "transmit confirmation timed out",
        ),
    ] {
        let (bus, _car) = engine_only_bus();
        let options = scan_options(false);
        let result = if drop_echo {
            super::read_module(cluster_probe_without_echo(bus), &options, "17").await
        } else {
            super::read_module(bus, &options, "17").await
        };

        for json in [false, true] {
            let mut output = Vec::new();
            let status =
                super::write_module_result(&mut output, &result, result.success(), json).unwrap();
            let output = String::from_utf8(output).unwrap();
            assert_eq!(status, ExitCode::FAILURE, "{output}");
            if json {
                let report = report(&output);
                assert_eq!(report["outcome"], outcome);
                assert_eq!(report["controller"]["read"], read);
                assert_eq!(report["controller"]["faults"]["state"], "unknown");
                assert!(report["reasons"][0].as_str().unwrap().contains(reason));
            } else {
                assert!(output.contains(reason), "{output}");
            }
        }
    }
}

#[tokio::test]
async fn unconfirmed_probe_fails_whole_scan_even_when_engine_responds() {
    for json in [false, true] {
        let (bus, _car) = engine_only_bus();
        let (status, output) = run(cluster_probe_without_echo(bus), json).await;

        assert_eq!(status, ExitCode::FAILURE, "{output}");
        if json {
            let report = report(&output);
            assert_eq!(report["complete"], false);
            let cluster = controller(&report, "17");
            assert_eq!(cluster["read"], "incomplete");
            assert_eq!(cluster["faults"]["state"], "unknown");
            assert_eq!(controller(&report, "01")["read"], "responded");
            assert!(warnings(&report).iter().any(|warning| {
                warning.starts_with("17 Instrument cluster")
                    && warning.contains("transmit confirmation timed out")
            }));
        } else {
            assert!(output.contains("SIM906016A"), "{output}");
            assert!(
                output.lines().any(|line| {
                    line.trim_start()
                        .starts_with("17 Instrument cluster (0x714):")
                        && line.contains("transmit confirmation timed out")
                }),
                "{output}"
            );
        }
    }
}

#[tokio::test]
async fn confirmed_silent_probe_still_allows_successful_scan() {
    let (bus, _car) = engine_only_bus();
    let (status, output) = run(bus, true).await;

    assert_eq!(status, ExitCode::SUCCESS, "{output}");
    let report = report(&output);
    let cluster = controller(&report, "17");
    assert_eq!(cluster["read"], "unreachable");
    assert_eq!(cluster["faults"]["state"], "unknown");
    assert_eq!(controller(&report, "01")["read"], "responded");
}

fn gateway_list_without_echo(bus: vbus::VirtualCan) -> DropRequestEcho {
    DropRequestEcho {
        bus,
        request_id: modules::GATEWAY_REQUEST_ID,
        payload_prefix: &[0x03, 0x22, 0x2A, 0x26],
    }
}

#[tokio::test]
async fn gateway_inventory_reports_missing_transmit_confirmation() {
    let (bus, _car) = engine_only_bus();
    let result = super::list_modules(gateway_list_without_echo(bus), &scan_options(false)).await;
    let mut output = Vec::new();
    let status = super::write_module_result(&mut output, &result, result.success(), true).unwrap();

    let report = report(&String::from_utf8(output).unwrap());
    assert_eq!(status, ExitCode::FAILURE);
    assert_eq!(report["outcome"], "unavailable");
    assert!(
        report["reason"]
            .as_str()
            .unwrap()
            .contains("transmit confirmation timed out")
    );
}
