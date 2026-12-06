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
    let options = ScanOptions {
        extended_session_fallback,
        probe_timeout: Duration::from_millis(100),
        response_timeout: Duration::from_millis(300),
        ..ScanOptions::default()
    };
    let mut output = Vec::new();
    let status = run_simulation(adapter, &options, json, &mut output)
        .await
        .unwrap();
    (status, String::from_utf8(output).unwrap())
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
            assert!(output.contains("Answered at first, then nothing usable:"));
            assert!(output.contains("17 Instrument cluster (0x714):"));
            assert!(output.contains("Timeout"));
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
