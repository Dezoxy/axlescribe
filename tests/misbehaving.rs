//! Modules that do not behave like the demo car.
//!
//! A scripted module answers from a closure, through the same ISO-TP code the
//! simulated car uses, so it can refuse, answer badly or go quiet.

use std::sync::Arc;
use std::time::Duration;

use automotive::StreamExt;
use automotive::can::{AsyncCanAdapter, Identifier};
use automotive::transports::isotp::{IsoTP, IsoTPConfig};
use axlescribe::modules::{self, GATEWAY_REQUEST_ID};
use axlescribe::report::DiagnosticReport;
use axlescribe::scan::{Discovery, ModuleReport, ScanOptions, ScanReport, scan};
use axlescribe::vbus;

const CLUSTER: u32 = 0x714;

fn options() -> ScanOptions {
    ScanOptions {
        probe_timeout: Duration::from_millis(100),
        response_timeout: Duration::from_millis(300),
        ..ScanOptions::default()
    }
}

/// Scan a bus whose only module sits at `request_id` and answers from `script`.
async fn scan_one(
    request_id: u32,
    options: ScanOptions,
    script: impl Fn(&[u8]) -> Vec<Vec<u8>> + Send + 'static,
) -> ScanReport {
    let (tester, car_end) = vbus::pair();
    let can = Arc::new(AsyncCanAdapter::new(car_end));
    let answer_on = Identifier::standard(modules::response_id(request_id)).unwrap();
    let config = IsoTPConfig::builder(answer_on)
        .rx_id(Identifier::standard(request_id).unwrap())
        .padding(0xAA)
        .build()
        .unwrap();
    let transport = IsoTP::new_owned(can, config);
    let mut requests = transport.clone().into_recv();
    let module = tokio::spawn(async move {
        while let Some(item) = requests.next().await {
            let Ok(request) = item else { continue };
            for answer in script(&request) {
                let _ = transport.send(&answer).await;
            }
        }
    });

    let report = scan(tester, &options).await;
    module.abort();
    report
}

/// A well-behaved module: probe, three-letter identification, no faults.
fn healthy(request: &[u8]) -> Vec<Vec<u8>> {
    match request {
        [0x3E, 0x00] => vec![vec![0x7E, 0x00]],
        [0x22, 0xF1, lo] => vec![vec![0x62, 0xF1, *lo, b'S', b'I', b'M']],
        [0x22, ..] => vec![vec![0x7F, 0x22, 0x31]],
        [0x19, 0x02, _] => vec![vec![0x59, 0x02, 0xFF]],
        [sid, ..] => vec![vec![0x7F, *sid, 0x11]],
        [] => vec![],
    }
}

fn only_module(report: &ScanReport) -> &ModuleReport {
    assert_eq!(report.modules.len(), 1, "{report:#?}");
    &report.modules[0]
}

#[tokio::test]
async fn a_module_that_refuses_the_probe_is_still_there() {
    let report = scan_one(CLUSTER, options(), |request| match request {
        [0x3E, 0x00] => vec![vec![0x7F, 0x3E, 0x11]],
        other => healthy(other),
    })
    .await;

    let cluster = only_module(&report);
    assert_eq!(cluster.target.request_id, CLUSTER);
    assert_eq!(cluster.ident.part_number.as_deref(), Some("SIM"));
    assert_eq!(cluster.faults, Ok(vec![]));
}

#[tokio::test]
async fn a_bad_answer_to_one_identifier_keeps_the_rest_and_still_reads_faults() {
    // System name answered with no data at all, which the protocol forbids.
    let report = scan_one(CLUSTER, options(), |request| match request {
        [0x22, 0xF1, 0x97] => vec![vec![0x62, 0xF1, 0x97]],
        other => healthy(other),
    })
    .await;

    let cluster = only_module(&report);
    assert_eq!(cluster.ident.part_number.as_deref(), Some("SIM"));
    assert_eq!(cluster.ident.hardware_version.as_deref(), Some("SIM"));
    assert_eq!(cluster.ident.system_name, None);
    // Reading stopped there, so the next identifier was never asked.
    assert_eq!(cluster.ident.odx_name, None);
    let reason = cluster.incomplete.as_deref().expect("says it stopped");
    assert!(reason.starts_with("stopped at 22 F197"), "{reason}");
    assert_eq!(cluster.faults, Ok(vec![]));
    assert!(!report.is_unreliable());
}

#[tokio::test]
async fn a_module_that_goes_quiet_after_the_probe_is_a_failure_not_an_absence() {
    let report = scan_one(CLUSTER, options(), |request| match request {
        [0x3E, 0x00] => vec![vec![0x7E, 0x00]],
        _ => vec![],
    })
    .await;

    assert!(report.modules.is_empty(), "{report:#?}");
    assert!(!report.silent.iter().any(|t| t.request_id == CLUSTER));
    assert_eq!(report.failed.len(), 1, "{report:#?}");
    assert_eq!(report.failed[0].0.request_id, CLUSTER);
    assert!(report.is_unreliable());
    assert!(report.to_string().contains("Answered at first"), "{report}");
}

#[tokio::test]
async fn a_fault_read_that_gets_no_answer_keeps_the_identification() {
    let report = scan_one(CLUSTER, options(), |request| match request {
        [0x19, ..] => vec![],
        other => healthy(other),
    })
    .await;

    let cluster = only_module(&report);
    assert_eq!(cluster.ident.odx_name.as_deref(), Some("SIM"));
    assert_eq!(cluster.incomplete, None);
    let reason = cluster.faults.as_ref().expect_err("fault read failed");
    // The report must not turn an unread list into "none".
    assert!(
        report.to_string().contains("faults       not read"),
        "{reason}"
    );
}

#[tokio::test]
async fn a_malformed_fault_list_is_an_error_not_an_empty_list() {
    // One whole record and one byte of a second.
    let report = scan_one(CLUSTER, options(), |request| match request {
        [0x19, 0x02, _] => vec![vec![0x59, 0x02, 0xFF, 0x03, 0x01, 0x00, 0x09, 0xD1]],
        other => healthy(other),
    })
    .await;

    let reason = only_module(&report)
        .faults
        .as_ref()
        .expect_err("a partial record is not a fault list");
    assert!(reason.contains("trailing"), "{reason}");
}

#[tokio::test]
async fn an_installation_list_of_the_wrong_length_is_named_as_the_reason_for_the_sweep() {
    let report = scan_one(GATEWAY_REQUEST_ID, options(), |request| match request {
        [0x22, 0x2A, 0x26] => {
            let mut answer = vec![0x62, 0x2A, 0x26];
            answer.extend_from_slice(&[0xFF; 31]);
            vec![answer]
        }
        other => healthy(other),
    })
    .await;

    assert_eq!(report.discovery, Discovery::TableSweep);
    let reason = report.sweep_reason.as_deref().expect("a reason");
    assert_eq!(reason, "its list has 31 bytes, not 32");
    assert!(report.to_string().contains(reason), "{report}");
    assert_eq!(only_module(&report).target.request_id, GATEWAY_REQUEST_ID);
}

#[tokio::test]
async fn a_gateway_that_refuses_its_list_is_named_as_the_reason_for_the_sweep() {
    let report = scan_one(GATEWAY_REQUEST_ID, options(), healthy).await;

    assert_eq!(report.discovery, Discovery::TableSweep);
    assert_eq!(
        report.sweep_reason.as_deref(),
        Some("refused: RequestOutOfRange (0x31)")
    );
}

#[tokio::test]
async fn access_denied_reads_offer_a_handoff_and_leave_faults_unknown() {
    let report = scan_one(GATEWAY_REQUEST_ID, extended(), |request| match request {
        [0x22, 0x2A, 0x26] => vec![vec![0x7F, 0x22, 0x33]],
        [0x19, ..] => vec![vec![0x7F, 0x19, 0x33]],
        other => healthy(other),
    })
    .await;

    let reason =
        "refused: SecurityAccessDenied (0x33); use an authorized diagnostic tool for this read";
    assert_eq!(report.discovery, Discovery::TableSweep);
    assert_eq!(report.sweep_reason.as_deref(), Some(reason));
    let gateway = only_module(&report);
    assert_eq!(gateway.faults.as_ref().unwrap_err(), reason);
    assert!(!gateway.extended_session);
    let text = report.to_string();
    assert!(text.contains("part number  SIM"), "{text}");
    assert!(
        text.contains(&format!("faults       not read ({reason})")),
        "{text}"
    );

    let json = serde_json::to_value(DiagnosticReport::from_simulation(&report)).unwrap();
    assert_eq!(json["schema_version"], 1);
    assert_eq!(json["complete"], false);
    let gateway = &json["controllers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|controller| controller["address"] == "19")
        .unwrap();
    assert_eq!(gateway["read"], "responded");
    assert_eq!(gateway["identification"]["part_number"], "SIM");
    assert_eq!(gateway["faults"]["state"], "unknown");
    assert!(gateway["faults"].get("records").is_none());
    assert!(
        json["warnings"].as_array().unwrap().iter().any(|warning| {
            let warning = warning.as_str().unwrap();
            warning.starts_with("19 CAN gateway") && warning.contains(reason)
        }),
        "{json}"
    );
}

fn extended() -> ScanOptions {
    ScanOptions {
        extended_session_fallback: true,
        ..options()
    }
}

#[tokio::test]
async fn a_module_that_refuses_the_extended_session_is_reported_as_left_alone() {
    let report = scan_one(CLUSTER, extended(), |request| match request {
        [0x19, ..] => vec![vec![0x7F, 0x19, 0x7F]],
        [0x10, 0x03] => vec![vec![0x7F, 0x10, 0x22]],
        other => healthy(other),
    })
    .await;

    let cluster = only_module(&report);
    assert!(!cluster.extended_session);
    let reason = cluster.faults.as_ref().expect_err("still refused");
    assert!(
        reason.contains("also refused the extended session"),
        "{reason}"
    );
}

#[tokio::test]
async fn a_session_request_with_an_unclear_answer_is_reported_as_requested() {
    // The module switches but answers without its timing record. The answer
    // is rejected as malformed; the module is in the extended session anyway.
    let report = scan_one(CLUSTER, extended(), |request| match request {
        [0x19, ..] => vec![vec![0x7F, 0x19, 0x7F]],
        [0x10, 0x03] => vec![vec![0x50, 0x03]],
        other => healthy(other),
    })
    .await;

    let cluster = only_module(&report);
    assert!(cluster.extended_session, "{report:#?}");
    let reason = cluster
        .faults
        .as_ref()
        .expect_err("fault read did not finish");
    assert!(reason.starts_with("session request:"), "{reason}");
    assert!(
        report
            .to_string()
            .contains("session      extended (requested by this scan)"),
        "{report}"
    );
}
