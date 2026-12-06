//! End to end: the real scan, the real ISO-TP and UDS code, a simulated car.

use std::time::Duration;

use axlescribe::dtc::DtcState;
use axlescribe::ident;
use axlescribe::scan::{Discovery, ModuleReport, ScanOptions, ScanReport, scan};
use axlescribe::sim::{self, SimCar, SimEcu};
use axlescribe::vbus;

fn quick() -> ScanOptions {
    ScanOptions {
        // The simulated car answers in a few milliseconds; a short probe keeps
        // the silent addresses from dominating the test time.
        probe_timeout: Duration::from_millis(150),
        ..ScanOptions::default()
    }
}

async fn scan_car(ecus: Vec<SimEcu>, options: ScanOptions) -> ScanReport {
    let (tester, car_end) = vbus::pair();
    let _car = SimCar::start(car_end, ecus).expect("simulated car starts");
    scan(tester, &options).await
}

fn module(report: &ScanReport, request_id: u32) -> &ModuleReport {
    report
        .modules
        .iter()
        .find(|m| m.target.request_id == request_id)
        .unwrap_or_else(|| panic!("module 0x{request_id:03X} not in report: {report:#?}"))
}

#[tokio::test]
async fn finds_the_modules_the_gateway_lists() {
    let report = scan_car(sim::demo_car(), quick()).await;

    assert_eq!(report.discovery, Discovery::InstallationList);
    let found: Vec<u32> = report.modules.iter().map(|m| m.target.request_id).collect();
    assert_eq!(found, [0x710, 0x70E, 0x714, 0x715, 0x7E0]);
    // Climate control is listed but does not answer.
    let silent: Vec<u32> = report.silent.iter().map(|t| t.request_id).collect();
    assert_eq!(silent, [0x746]);
    assert_eq!(report.unsupported_nodes, [0x90]);
    assert!(report.failed.is_empty(), "{:?}", report.failed);
    assert_eq!(report.sweep_reason, None);
    assert!(!report.is_unreliable());
}

#[tokio::test]
async fn reads_identification_including_answers_longer_than_one_frame() {
    let report = scan_car(sim::demo_car(), quick()).await;

    // 17 bytes: a first frame, a flow control from us, two more frames.
    assert_eq!(report.vin.as_deref(), Some("WVWZZZSIM00000001"));

    let cluster = module(&report, 0x714);
    assert_eq!(cluster.target.response_id, 0x77E);
    assert_eq!(cluster.ident.part_number.as_deref(), Some("SIM920740A"));
    assert_eq!(cluster.ident.software_version.as_deref(), Some("0004"));
    assert_eq!(cluster.ident.hardware_number.as_deref(), Some("HW-920740A"));
    assert_eq!(cluster.ident.hardware_version.as_deref(), Some("004"));
    assert_eq!(cluster.incomplete, None);
    assert_eq!(cluster.ident.system_name.as_deref(), Some("SIM KOMBI"));
    assert_eq!(
        cluster.ident.odx_name.as_deref(),
        Some("EV_SimDashBoardMQB")
    );

    // The airbag module has no system name; that is a gap, not a failure.
    let airbag = module(&report, 0x715);
    assert_eq!(airbag.ident.system_name, None);
    assert_eq!(airbag.ident.part_number.as_deref(), Some("SIM959655A"));
}

#[tokio::test]
async fn reads_faults_and_leaves_out_untested_entries() {
    let report = scan_car(sim::demo_car(), quick()).await;

    let engine = module(&report, 0x7E0);
    let faults = engine.faults.as_ref().expect("engine faults read");
    // The third stored entry has only "test not completed" bits and is not asked for.
    assert_eq!(faults.len(), 2);
    assert_eq!(faults[0].sae(), "P0301");
    assert_eq!(faults[0].state(), DtcState::Active);
    assert_eq!(faults[1].state(), DtcState::Stored);

    assert_eq!(module(&report, 0x714).faults, Ok(vec![]));
}

#[tokio::test]
async fn waits_for_a_module_that_answers_pending_first() {
    let report = scan_car(sim::demo_car(), quick()).await;

    let faults = module(&report, 0x70E).faults.as_ref().expect("faults read");
    assert_eq!(faults.len(), 1);
    assert_eq!(faults[0].number(), 0x903E12);
}

#[tokio::test]
async fn stays_in_the_default_session_unless_told_otherwise() {
    let report = scan_car(sim::demo_car(), quick()).await;

    let airbag = module(&report, 0x715);
    assert!(!airbag.extended_session);
    let reason = airbag
        .faults
        .as_ref()
        .expect_err("refused in default session");
    assert!(reason.contains("needs the extended session"), "{reason}");
    assert!(report.modules.iter().all(|m| !m.extended_session));
}

#[tokio::test]
async fn opens_the_extended_session_only_where_a_module_asks_for_it() {
    let options = ScanOptions {
        extended_session_fallback: true,
        ..quick()
    };
    let report = scan_car(sim::demo_car(), options).await;

    let airbag = module(&report, 0x715);
    assert!(airbag.extended_session);
    assert_eq!(airbag.faults.as_ref().map(Vec::len), Ok(1));
    // No other module asked, so no other module was switched.
    let switched: Vec<u32> = report
        .modules
        .iter()
        .filter(|m| m.extended_session)
        .map(|m| m.target.request_id)
        .collect();
    assert_eq!(switched, [0x715]);
}

#[tokio::test]
async fn sweeps_the_known_addresses_when_the_gateway_has_no_list() {
    let mut car = sim::demo_car();
    for ecu in &mut car {
        ecu.dids.retain(|(did, _)| *did != ident::INSTALLATION_LIST);
    }
    let options = ScanOptions {
        probe_timeout: Duration::from_millis(60),
        ..ScanOptions::default()
    };
    let report = scan_car(car, options).await;

    assert_eq!(report.discovery, Discovery::TableSweep);
    let mut found: Vec<u32> = report.modules.iter().map(|m| m.target.request_id).collect();
    found.sort_unstable();
    assert_eq!(found, [0x70E, 0x710, 0x714, 0x715, 0x7E0]);
    assert!(report.unsupported_nodes.is_empty());
    assert!(report.failed.is_empty(), "{:?}", report.failed);
}

#[tokio::test]
async fn an_empty_bus_gives_an_empty_report_not_an_error() {
    let options = ScanOptions {
        probe_timeout: Duration::from_millis(30),
        response_timeout: Duration::from_millis(100),
        ..ScanOptions::default()
    };
    let report = scan_car(vec![], options).await;

    assert_eq!(report.discovery, Discovery::TableSweep);
    assert!(report.modules.is_empty());
    assert_eq!(report.vin, None);
    assert_eq!(report.silent.len(), axlescribe::modules::KNOWN.len());
    // An empty answer is said out loud and is not a scan to rely on.
    assert_eq!(report.sweep_reason.as_deref(), Some("no answer"));
    assert!(report.is_unreliable());
    assert!(report.to_string().contains("Nothing answered."), "{report}");
}

#[tokio::test]
async fn the_text_report_names_modules_and_faults() {
    let text = scan_car(sim::demo_car(), quick()).await.to_string();

    assert!(text.contains("VIN: WVWZZZSIM00000001"), "{text}");
    assert!(text.contains("19 CAN gateway (0x710)"), "{text}");
    assert!(
        text.contains("030100 (dec 196864, P0301-00) [active] status 0x09"),
        "{text}"
    );
    assert!(text.contains("08 Climate control (0x746)"), "{text}");
    assert!(text.contains("0x90"), "{text}");
}
