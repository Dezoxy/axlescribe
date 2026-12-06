use axlescribe::{autoscan::parse, compare::compare};
use serde_json::{Value, json};
use std::process::Command;

const BEFORE: &str = include_str!("fixtures/sim-autoscan.txt");
const AFTER: &str = include_str!("fixtures/sim-followup.txt");
const A: &str = "tests/fixtures/sim-autoscan.txt";
const B: &str = "tests/fixtures/sim-followup.txt";
const INTERRUPTED: &str = "tests/fixtures/sim-interrupted.txt";

fn comparison(a: &str, b: &str) -> Value {
    let a = parse(a.as_bytes()).unwrap();
    let b = parse(b.as_bytes()).unwrap();
    serde_json::to_value(compare(&a, &b).unwrap()).unwrap()
}

fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_axlescribe"))
        .arg("compare")
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn cli_compares_faults_and_controller_evidence_in_both_formats() {
    let output = run(&["--json", A, B]);
    assert!(output.status.success() && output.stderr.is_empty());
    let j: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(j["schema_version"], 1);
    let engine = &j["controllers"][0]["faults"]["codes"];
    for (i, code, outcome) in [
        (0, "01234", "no_longer_reported"),
        (1, "24567", "still_reported"),
        (2, "32100", "new"),
    ] {
        assert_eq!(engine[i]["code"], code);
        assert_eq!(engine[i]["outcome"], outcome);
    }
    assert_eq!(engine[1]["status_changed"], true);
    assert_eq!(engine[1]["before"][0]["status"], "101");
    assert_eq!(engine[1]["after"][0]["status"], "010");
    let steering = &j["controllers"][1];
    assert_eq!(steering["read_state_changed"], true);
    assert_eq!(steering["gateway_status_changed"], true);
    assert_eq!(steering["before"]["read"], "listed_only");
    assert_eq!(steering["after"]["read"], "responded");
    assert_eq!(steering["before"]["gateway_status"], "OK 0000");
    assert_eq!(steering["after"]["gateway_status"], "Malfunction 0010");
    assert_eq!(steering["faults"]["codes"][0]["outcome"], "unknown_before");
    let text = run(&[B, A]);
    assert!(text.status.success());
    let text = String::from_utf8(text.stdout).unwrap();
    for line in [
        "01234: new",
        "03500: unknown after",
        "24567: still reported (status changed)",
        "32100: no longer reported",
    ] {
        assert!(text.contains(line));
    }
}

#[test]
fn unread_absent_and_partial_controllers_preserve_uncertainty() {
    let unreachable = "VCDS Version: X\nAddress 01: Engine\nCannot be reached\nEnd----------";
    let j = comparison(AFTER, unreachable);
    assert_eq!(j["complete"], false);
    assert_eq!(j["controllers"][0]["after"]["read"], "unreachable");
    assert!(j["controllers"][1]["after"].is_null());
    for c in &j["controllers"].as_array().unwrap()[..2] {
        assert!(
            c["faults"]["codes"]
                .as_array()
                .unwrap()
                .iter()
                .all(|f| f["outcome"] == "unknown_after")
        );
    }
    let partial = AFTER.split_once("32100 -").unwrap().0;
    let j = comparison(BEFORE, partial);
    let codes = &j["controllers"][0]["faults"]["codes"];
    assert_eq!(codes[0]["outcome"], "unknown_after");
    assert_eq!(codes[1]["outcome"], "still_reported");
    let j = comparison(partial, BEFORE);
    assert_eq!(
        j["controllers"][0]["faults"]["codes"][0]["outcome"],
        "unknown_before"
    );
}

#[test]
fn repeated_controller_sections_cannot_establish_absence() {
    let duplicate = AFTER.replace(
        "End---",
        "Address 01: Engine (SIM)\n1 Fault Found:\n01234 - SIM temperature signal\nEnd---",
    );
    for (result, side, missing) in [
        (comparison(BEFORE, &duplicate), "after", "unknown_after"),
        (comparison(&duplicate, BEFORE), "before", "unknown_before"),
    ] {
        let engine = &result["controllers"][0];
        let codes = &engine["faults"]["codes"];
        assert_eq!(codes[0]["code"], "01234");
        assert_eq!(codes[0]["outcome"], missing);
        assert_eq!(codes[1]["code"], "24567");
        assert_eq!(codes[1]["outcome"], "still_reported");
        assert_eq!(engine[side]["read"], "incomplete");
        assert_eq!(engine[side]["fault_read"], "partial");
        assert_eq!(engine[side]["reported_fault_count"], 2);
        assert_eq!(result["complete"], false);
    }
}

#[test]
fn missing_vin_warns_different_vins_reject() {
    let a = parse(BEFORE.as_bytes()).unwrap();
    let different = parse(
        AFTER
            .replace("SIM00000000000001", "SIM00000000000002")
            .as_bytes(),
    )
    .unwrap();
    assert!(matches!(
        compare(&a, &different),
        Err("the scans report different VINs")
    ));
    for missing in ["", "-----------------", "N/A"] {
        let j = comparison(BEFORE, &AFTER.replace("SIM00000000000001", missing));
        assert!(j["after_vin"].is_null());
        assert_eq!(j["complete"], true);
        assert!(j["warnings"][0].as_str().unwrap().contains("VIN"));
    }
}

#[test]
fn identity_conflict_keeps_separate_fault_lists() {
    for old in ["SIM-ENG-1", "SIM-HW-1", "SIM-SERIAL-1"] {
        let j = comparison(BEFORE, &AFTER.replace(old, "SIM-REPLACEMENT"));
        let faults = &j["controllers"][0]["faults"];
        assert_eq!(faults["kind"], "identity_changed");
        assert_eq!(faults["before"][0]["code"], "01234");
        assert_eq!(faults["after"][0]["code"], "24567");
        assert!(faults.get("codes").is_none());
    }
    let j = comparison(BEFORE, &AFTER.replace("SIM-SERIAL-1", "------------"));
    assert_eq!(j["controllers"][0]["faults"]["kind"], "compared");
}

#[test]
fn duplicate_codes_keep_all_observations_without_pairing_statuses() {
    let j = comparison(BEFORE, &AFTER.replace("32100 -", "24567 -"));
    let code = &j["controllers"][0]["faults"]["codes"][1];
    assert_eq!(code["outcome"], "still_reported");
    assert_eq!(code["after"].as_array().unwrap().len(), 2);
    assert!(code["status_changed"].is_null());
    let same = comparison(BEFORE, BEFORE);
    assert_eq!(
        same["controllers"][0]["faults"]["codes"][0]["status_changed"],
        false
    );
}

#[test]
fn cli_distinguishes_partial_invalid_and_usage() {
    let o = run(&[A, INTERRUPTED, "--json"]);
    assert_eq!(o.status.code(), Some(1));
    let j: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(j["complete"], false);
    assert!(
        j["warnings"]
            .as_array()
            .unwrap()
            .contains(&json!("after: Gateway discovery failed"))
    );
    for (args, code, msg) in [
        (vec![A], 2, "Usage"),
        (vec![A, B, A], 2, "Usage"),
        (vec!["--bad", A], 2, "Usage"),
        (vec!["Cargo.toml", A], 1, "before scan"),
        (vec![A, "missing-sim-file"], 1, "after scan"),
    ] {
        let o = run(&args);
        assert_eq!(o.status.code(), Some(code));
        assert!(o.stdout.is_empty());
        assert!(String::from_utf8_lossy(&o.stderr).contains(msg));
    }
}
