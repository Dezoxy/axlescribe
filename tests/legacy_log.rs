use axlescribe::measurement_log;
use serde_json::{Value, json};
use std::process::Command;

const FIXTURE: &str = "tests/fixtures/sim-legacy-measurements.csv";

#[test]
fn legacy_log_replays_active_groups_and_recovers_at_the_next_header() {
    let output = Command::new(env!("CARGO_BIN_EXE_axlescribe"))
        .args(["replay-log", FIXTURE, "--json"])
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["schema_version"], 1);
    assert_eq!(report["source"], "vcds_measurement_log");
    assert_eq!(report["complete"], false);
    let warnings = report["warnings"].as_array().unwrap();
    assert!(!warnings.is_empty());
    for warning in warnings {
        let warning = warning.as_str().unwrap();
        assert!(warning.contains("line 6:"), "{warning}");
        assert!(warning.contains("invalid timestamp"), "{warning}");
    }

    let sections = report["sections"].as_array().unwrap();
    assert_eq!(sections.len(), 2);
    let first = &sections[0];
    assert_eq!(
        first["signals"],
        json!([
            {"group": "007", "field": 1, "name": "SIM Probe", "unit": "V"},
            {"group": "007", "field": 2, "name": "SIM Probe", "unit": "V"},
            {"group": "007", "field": 3, "name": "SIM Mode", "unit": null},
            {"group": "007", "field": 4, "name": "SIM Count", "unit": null},
            {"group": "042", "field": 1, "name": "SIM Probe", "unit": "°C"},
            {"group": "042", "field": 2, "name": "SIM Status", "unit": null},
            {"group": "042", "field": 3, "name": "SIM Target", "unit": "kPa"},
            {"group": "042", "field": 4, "name": "SIM Load", "unit": "%"}
        ])
    );
    let readings = first["readings"].as_array().unwrap();
    let times_and_signals: Vec<_> = readings
        .iter()
        .map(|r| (r["time"].as_str().unwrap(), r["signal"].as_u64().unwrap()))
        .collect();
    assert_eq!(
        times_and_signals,
        [
            ("0.10", 5),
            ("0.10", 6),
            ("0.10", 7),
            ("0.10", 8),
            ("0.20", 1),
            ("0.20", 2),
            ("0.20", 3),
            ("0.20", 4),
            ("0.40", 5),
            ("0.40", 6),
            ("0.40", 7),
            ("0.40", 8),
        ]
    );
    assert_eq!(readings[7]["value"], "005");
    assert_eq!(readings[11]["value"], Value::Null);
    let untimed = first["untimed"].as_array().unwrap();
    assert_eq!(
        untimed.first().unwrap(),
        &json!({"signal": 1, "row": 6, "time": "SIM bad time", "value": "13.30"})
    );
    assert!(untimed.iter().any(|r| r["value"] == "SIM Idle"));
    assert_eq!(first["markers"], json!([{"row": 5, "value": "SIM mark"}]));

    let second = &sections[1];
    assert_eq!(second["signals"][0]["group"], "003");
    assert_eq!(
        second["signals"][0]["name"],
        "SIM Probe Secondary (SIM Sensor)"
    );
    assert_eq!(second["signals"][4]["group"], "007");
    assert_eq!(second["readings"][0]["time"], "0.00");
    assert_eq!(second["readings"][0]["row"], 13);
    assert_eq!(second["untimed"], json!([]));

    let output = Command::new(env!("CARGO_BIN_EXE_axlescribe"))
        .args(["replay-log", FIXTURE])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stderr.is_empty());
    let text = std::str::from_utf8(&output.stdout).unwrap();
    for evidence in [
        "007",
        "042",
        "SIM Probe Secondary",
        "SIM bad time",
        "SIM Idle",
    ] {
        assert!(text.contains(evidence), "{text}");
    }
}

#[test]
fn log_recovers_from_an_incomplete_legacy_header_at_a_named_header() {
    let input = concat!(
        ",Group A:,'007\n",
        ",,SIM One,SIM Two,SIM Three,SIM Four\n",
        ",TIME,,,,\n",
        "Marker,STAMP,,,,\n",
        ",Group A:,SIM One,SIM Two,SIM Three,SIM Four\n",
        "Marker,TIME,SIM Value,0.10,Loc. SIM value,SIM Four\n",
        ",Group A:,'042\n",
        ",,SIM Orphaned Label,,,,\n",
        "Marker,TIME,Loc. IDE00001\n",
        ",STAMP,SIM Named\n",
        ",,V\n",
        ",0.20,SIM Named Value\n",
    );
    let report = measurement_log::parse(input.as_bytes()).unwrap();
    let json = serde_json::to_value(report).unwrap();
    let sections = json["sections"].as_array().unwrap();
    assert_eq!(sections.len(), 2);
    assert_eq!(sections[0]["signals"][0]["group"], "007");
    let untimed = sections[0]["untimed"].as_array().unwrap();
    assert_eq!(untimed.len(), 8);
    assert_eq!(untimed[0]["time"], "Group A:");
    assert_eq!(untimed[4]["time"], "TIME");
    assert_eq!(
        sections[0]["markers"],
        json!([{"row": 6, "value": "Marker"}])
    );
    assert_eq!(sections[1]["signals"][0]["id"], "IDE00001");
    assert_eq!(sections[1]["readings"][0]["value"], "SIM Named Value");
    let warnings = json["warnings"].as_array().unwrap();
    assert!(
        warnings
            .iter()
            .any(|warning| warning == "line 7: incomplete measurement header")
    );
}
