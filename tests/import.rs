use std::process::Command;

use axlescribe::{
    autoscan,
    report::{FaultRead, ReadState},
};
use serde_json::Value;

const COMPLETE: &str = include_str!("fixtures/sim-autoscan.txt");
const INTERRUPTED: &str = include_str!("fixtures/sim-interrupted.txt");

#[test]
fn separates_gateway_evidence_and_detailed_reads() {
    let report = autoscan::parse(COMPLETE.as_bytes()).unwrap();
    assert!(report.complete);
    assert_eq!(report.vin.as_deref(), Some("SIM00000000000001"));
    assert_eq!(report.license_plate.as_deref(), Some("SIM-001"));
    assert_eq!(report.planned_addresses, ["01", "04", "17"]);
    let engine = &report.controllers[0];
    assert_eq!(engine.request_id, None);
    assert_eq!(
        engine.identification.system_name.as_deref(),
        Some("SIM Engine")
    );
    assert_eq!(engine.serial_number.as_deref(), Some("SIM-SERIAL-1"));
    assert_eq!(report.controllers[1].read, ReadState::ListedOnly);
    assert_eq!(report.controllers[1].faults, FaultRead::Unknown);
    assert_eq!(report.controllers[2].faults, FaultRead::Read(vec![]));
    let FaultRead::Read(faults) = &engine.faults else {
        panic!("expected fault records")
    };
    assert_eq!(faults.len(), 2);
    assert_eq!(faults[0].code, "01234");
    assert_eq!(faults[0].status.as_deref(), Some("01101000"));
    assert_eq!(faults[0].freeze_frames[0][3].value, "26 °C");
    assert_eq!(faults[1].sae_code.as_deref(), Some("P1234"));
    assert_eq!(faults[1].status.as_deref(), Some("101"));
    assert_eq!(faults[1].freeze_frames[0][0].name, "Mileage");
}

#[test]
fn windows_text_and_control_characters() {
    let mut bytes = COMPLETE
        .replace("°", "~")
        .replace('\n', "\r\n")
        .into_bytes();
    for b in &mut bytes {
        if *b == b'~' {
            *b = 0xb0;
        }
    }
    assert!(
        autoscan::parse(&bytes)
            .unwrap()
            .to_string()
            .contains("26 °C")
    );
    for b in [
        &b"random text"[..],
        b"VCDS Version: X\nScan: \x1b[2J",
        b"\x00",
    ] {
        assert!(autoscan::parse(b).is_err());
    }
}

#[test]
fn interrupted_and_truncated_reads_preserve_available_evidence() {
    let r = autoscan::parse(INTERRUPTED.as_bytes()).unwrap();
    assert!(!r.complete && r.controllers.is_empty());
    let partial = COMPLETE.split_once("24567 -").unwrap().0;
    let r = autoscan::parse(partial.as_bytes()).unwrap();
    assert!(!r.complete);
    assert!(matches!(&r.controllers[0].faults,FaultRead::Partial(v) if v.len()==1));
    let s = COMPLETE.replace("No fault code found.", "Cannot be reached");
    let r = autoscan::parse(s.as_bytes()).unwrap();
    assert!(!r.complete);
    assert_eq!(r.controllers[2].read, ReadState::Unreachable);
    assert_eq!(r.controllers[2].faults, FaultRead::Unknown);
}

fn cli(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_axlescribe"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn import_cli_exit_codes_and_streams() {
    let ok = cli(&["import", "--json", "tests/fixtures/sim-autoscan.txt"]);
    assert_eq!(ok.status.code(), Some(0));
    assert!(ok.stderr.is_empty());
    let json: Value = serde_json::from_slice(&ok.stdout).unwrap();
    assert_eq!(json["schema_version"], 1);
    assert_eq!(json["source"], "vcds_auto_scan");
    assert_eq!(json["complete"], true);
    let partial = cli(&["import", "tests/fixtures/sim-interrupted.txt"]);
    assert_eq!(partial.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&partial.stdout).contains("Gateway discovery failed"));
    for (args, code) in [
        (vec!["import"], 2),
        (vec!["import", "--invalid"], 2),
        (vec!["import", "missing-sim-file"], 1),
        (vec!["import", "Cargo.toml"], 1),
    ] {
        let o = cli(&args);
        assert_eq!(o.status.code(), Some(code));
        assert!(o.stdout.is_empty() && !o.stderr.is_empty());
    }
}

#[test]
fn simulation_exposes_the_shared_json_model() {
    let o = cli(&["--sim", "--json"]);
    assert!(o.status.success());
    let j: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(j["schema_version"], 1);
    assert_eq!(j["source"], "simulation");
    let cs = j["controllers"].as_array().unwrap();
    assert!(
        cs.iter()
            .any(|c| c["request_id"] == 0x710 && c["address"] == "19")
    );
    assert!(cs.iter().any(|c| c["faults"]["state"] == "unknown"));
}
