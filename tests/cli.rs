//! The command line: flags, which stream each message goes to, exit status.
//!
//! These run the built binary with its standard demo car. The in-process tests
//! in `src/sim_cli_tests.rs` exercise the command's report and exit handling
//! with simulated transport failures.

use std::process::{Command, Output};

use serde_json::Value;

fn axlescribe(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_axlescribe"))
        .args(args)
        .output()
        .expect("the binary runs")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

const AIRBAG_FAULTS_UNREAD: &str = "faults       not read";

#[test]
fn a_simulated_scan_says_so_first_and_exits_0() {
    let output = axlescribe(&["--sim"]);

    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let report = stdout(&output);
    assert!(
        report.starts_with("SIMULATED CAR: every value below is invented.\n"),
        "{report}"
    );
    assert!(report.contains("19 CAN gateway (0x710)"), "{report}");
    // The demo airbag module refuses its fault list in the default session.
    assert!(report.contains(AIRBAG_FAULTS_UNREAD), "{report}");
    assert_eq!(stderr(&output), "");
}

#[test]
fn simulation_text_and_json_preserve_controller_evidence() {
    let text = axlescribe(&["--sim"]);
    let json = axlescribe(&["--sim", "--json"]);
    for output in [&text, &json] {
        assert_eq!(output.status.code(), Some(0), "{}", stderr(output));
        assert_eq!(stderr(output), "");
    }

    let text = stdout(&text);
    let json: Value = serde_json::from_slice(&json.stdout).expect("a JSON simulation report");
    assert_eq!(json["source"], "simulation");
    assert_eq!(json["complete"], false);
    assert!(text.contains(&format!("VIN: {}", json["vin"].as_str().unwrap())));
    assert!(text.contains("Modules found by: gateway installation list"));
    let warnings = json["warnings"].as_array().unwrap();
    assert!(
        warnings
            .iter()
            .any(|warning| warning == "Unsupported gateway node 0x90")
    );
    assert!(text.lines().any(|line| {
        line.starts_with("Listed by the gateway but not addressable") && line.ends_with("0x90")
    }));

    let controllers = json["controllers"].as_array().unwrap();
    let expected = [
        ("19", "responded", "read", 0),
        ("09", "responded", "read", 1),
        ("17", "responded", "read", 0),
        ("15", "responded", "unknown", 0),
        ("01", "responded", "read", 2),
        ("08", "unreachable", "unknown", 0),
    ];
    assert_eq!(controllers.len(), expected.len());
    for (address, read, fault_state, fault_count) in expected {
        let controller = controllers
            .iter()
            .find(|c| c["address"] == address)
            .unwrap();
        assert_eq!(controller["read"], read, "{address}");
        let heading = format!(
            "{address} {} (0x{:X})",
            controller["name"].as_str().unwrap(),
            controller["request_id"].as_u64().unwrap()
        );
        let section = text
            .split("\n\n")
            .find(|section| section.lines().any(|line| line.trim() == heading))
            .unwrap_or_else(|| panic!("missing text controller {heading}"));
        let faults = &controller["faults"];
        assert_eq!(faults["state"], fault_state, "{address}");

        if read == "unreachable" {
            assert!(section.starts_with("No answer from:"), "{section}");
            assert!(faults.get("records").is_none());
            continue;
        }

        for key in ["part_number", "odx_name"] {
            let value = controller["identification"][key].as_str().unwrap();
            assert!(section.contains(value), "{section}");
        }
        let summary = section
            .lines()
            .find_map(|line| line.trim().strip_prefix("faults ").map(str::trim_start))
            .unwrap();
        if fault_state == "unknown" {
            let reason = summary
                .strip_prefix("not read (")
                .unwrap()
                .strip_suffix(')')
                .unwrap();
            assert!(
                warnings
                    .iter()
                    .any(|warning| warning == &format!("{heading}: {reason}"))
            );
            assert!(faults.get("records").is_none());
            continue;
        }

        let records = faults["records"].as_array().unwrap();
        assert_eq!(records.len(), fault_count, "{address}");
        if records.is_empty() {
            assert_eq!(summary, "none", "{address}");
        } else {
            assert_eq!(summary.parse::<usize>(), Ok(fault_count), "{address}");
        }
        for record in records {
            let code = record["code"].as_str().unwrap();
            let detail = record["details"][0].as_str().unwrap();
            let status = record["status"].as_str().unwrap();
            assert!(
                section.lines().any(|line| {
                    line.split_whitespace().next() == Some(code)
                        && line.contains(detail)
                        && line.ends_with(status)
                }),
                "{address}: {record} missing from {section}"
            );
        }
    }
}

#[test]
fn the_extended_session_flag_reads_the_list_the_default_scan_cannot() {
    let output = axlescribe(&["--sim", "--extended-session"]);

    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let report = stdout(&output);
    assert!(
        report.contains("session      extended (requested by this scan)"),
        "{report}"
    );
    assert!(!report.contains(AIRBAG_FAULTS_UNREAD), "{report}");
}

#[test]
fn help_goes_to_stdout_and_exits_0() {
    for flag in ["-h", "--help"] {
        let output = axlescribe(&[flag]);

        assert_eq!(output.status.code(), Some(0), "{flag}");
        assert!(
            stdout(&output).contains("Usage: axlescribe --sim"),
            "{flag}: {}",
            stdout(&output)
        );
        assert_eq!(stderr(&output), "", "{flag}");
    }
}

#[test]
fn an_unknown_argument_is_named_and_exits_2_before_any_scan() {
    // Also after --sim: the arguments are checked before anything runs.
    for args in [&["--bogus"][..], &["--sim", "--bogus"]] {
        let output = axlescribe(args);

        assert_eq!(output.status.code(), Some(2), "{args:?}");
        let message = stderr(&output);
        assert!(
            message.starts_with("axlescribe: unknown argument '--bogus'"),
            "{args:?}: {message}"
        );
        assert!(message.contains("Usage: axlescribe --sim"), "{message}");
        assert_eq!(stdout(&output), "", "{args:?}: no scan output");
    }
}

#[test]
fn without_sim_it_refuses_and_exits_2_since_no_adapter_is_supported() {
    let output = axlescribe(&[]);

    assert_eq!(output.status.code(), Some(2));
    let message = stderr(&output);
    assert!(
        message.starts_with("axlescribe: no hardware adapter is supported yet; run with --sim"),
        "{message}"
    );
    assert_eq!(stdout(&output), "", "no scan output");
}

#[test]
fn the_simulator_lists_gateway_entries_with_their_logical_addresses() {
    let output = axlescribe(&["--sim", "--list-modules"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let text = stdout(&output);
    assert!(
        text.contains("08") && text.contains("Climate control"),
        "{text}"
    );
    assert!(text.contains("0x90"), "{text}");
    assert!(!text.contains("P0301"), "{text}");

    let output = axlescribe(&["--sim", "--list-modules", "--json"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let json: Value = serde_json::from_slice(&output.stdout).expect("a JSON installation list");
    assert_eq!(json["schema_version"], 1);
    assert_eq!(json["source"], "simulation");
    assert_eq!(json["outcome"], "available");
    let nodes = json["nodes"].as_array().unwrap();
    assert!(nodes.iter().any(|entry| {
        entry["node"] == 0x46 && entry["address"] == "08" && entry["status"] == "known"
    }));
    assert!(nodes.iter().any(|entry| {
        entry["node"] == 0x90 && entry["status"] == "unsupported" && entry["address"].is_null()
    }));
    assert!(!nodes.iter().any(|entry| entry["node"] == 0));
}

#[test]
fn a_simulator_selection_reports_only_the_selected_engine_and_its_faults() {
    let output = axlescribe(&["--sim", "--module", "01"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(stderr(&output), "");
    let text = stdout(&output);
    assert!(text.contains("01 Engine"), "{text}");
    assert!(text.contains("P0301") && text.contains("P0171"), "{text}");
    assert!(!text.contains("Central electrics"), "{text}");

    let output = axlescribe(&["--sim", "--module", "01", "--json"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(stderr(&output), "");
    let json: Value = serde_json::from_slice(&output.stdout).expect("a JSON controller report");
    assert_eq!(json["schema_version"], 1);
    assert_eq!(json["source"], "simulation");
    assert_eq!(json["outcome"], "complete");
    assert_eq!(json["address"], "01");
    let identification = &json["controller"]["identification"];
    for (label, key, value) in [
        ("Part number", "part_number", "SIM906016A"),
        ("Software version", "software_version", "0002"),
        ("Hardware", "hardware_number", "HW-906016A"),
        ("Hardware version", "hardware_version", "002"),
        ("Component", "system_name", "SIM ENGINE"),
        ("Dataset", "odx_name", "EV_SimEngine"),
    ] {
        assert_eq!(identification[key], value, "{key}");
        let expected = format!("{label}: {value}");
        assert!(text.lines().any(|line| line.trim() == expected), "{text}");
    }
    let faults = json["controller"]["faults"]["records"].as_array().unwrap();
    let codes: Vec<_> = faults
        .iter()
        .map(|record| record["sae_code"].as_str().unwrap())
        .collect();
    assert_eq!(codes, ["P0301", "P0171"]);
}

#[test]
fn a_simulator_selection_distinguishes_unavailable_controllers_from_partial_reads() {
    for (address, outcome) in [
        ("08", "no_response"),
        ("a5", "no_response"),
        ("FF", "unknown_address"),
    ] {
        let output = axlescribe(&["--sim", "--module", address, "--json"]);
        assert_eq!(
            output.status.code(),
            Some(1),
            "{address}: {}",
            stderr(&output)
        );
        let json: Value = serde_json::from_slice(&output.stdout).expect("a JSON controller report");
        assert_eq!(json["outcome"], outcome, "{address}: {json}");
        assert_eq!(json["address"], address.to_ascii_uppercase());
    }
}

#[test]
fn a_partial_simulator_selection_keeps_known_identification() {
    let output = axlescribe(&["--sim", "--module", "15"]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert_eq!(stderr(&output), "");
    let text = stdout(&output);
    assert!(text.contains("Selected module 15: partial"), "{text}");
    assert!(text.contains("Software version: 0005"), "{text}");
    assert!(text.contains("Component: unknown"), "{text}");
    assert!(text.contains("Faults: unread"), "{text}");

    let output = axlescribe(&["--sim", "--module", "15", "--json"]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert_eq!(stderr(&output), "");
    let json: Value = serde_json::from_slice(&output.stdout).expect("a JSON controller report");
    assert_eq!(json["schema_version"], 1);
    assert_eq!(json["source"], "simulation");
    assert_eq!(json["address"], "15");
    assert_eq!(json["outcome"], "partial");
    let identification = &json["controller"]["identification"];
    assert_eq!(identification["software_version"], "0005");
    assert_eq!(identification.get("system_name"), Some(&Value::Null));
    assert_eq!(json["controller"]["faults"]["state"], "unknown");
}

#[test]
fn invalid_simulator_selection_arguments_produce_a_usage_error() {
    for args in [
        &["--sim", "--module"][..],
        &["--sim", "--module", "xyz"],
        &["--sim", "--module", "7E0"],
        &["--sim", "--module", "0x7E0"],
        &["--sim", "--module", "01", "--list-modules"],
        &["--sim", "--module", "01", "--module", "08"],
        &["--list-modules"],
        &["--module", "01"],
    ] {
        let output = axlescribe(args);
        assert_eq!(
            output.status.code(),
            Some(2),
            "{args:?}: {}",
            stderr(&output)
        );
        assert_eq!(stdout(&output), "", "{args:?}");
        assert!(
            stderr(&output).contains("Usage:"),
            "{args:?}: {}",
            stderr(&output)
        );
    }
}
