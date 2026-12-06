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
