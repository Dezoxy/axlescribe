use serde_json::{Value, json};
use std::process::{Command, Output};

const COMPLETE: &str = "tests/fixtures/sim-autoscan.txt";
const PARTIAL: &str = "tests/fixtures/inspect-partial.txt";
const INTERRUPTED: &str = "tests/fixtures/sim-interrupted.txt";
const MISSING: &str = "missing-inspect-fixture.txt";

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_axlescribe"))
        .args(args)
        .output()
        .unwrap()
}

fn json_output(args: &[&str], code: i32) -> Value {
    let output = run(args);
    assert_eq!(
        output.status.code(),
        Some(code),
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty(), "{args:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

fn assert_metadata(result: &Value, imported: &Value, outcome: &str) {
    for field in ["schema_version", "source", "complete", "warnings"] {
        assert_eq!(result[field], imported[field], "{field}");
    }
    assert_eq!(result["outcome"], outcome);
}

#[test]
fn json_list_and_detail_preserve_imported_evidence() {
    let imported = json_output(&["import", "--json", COMPLETE], 0);
    let list = json_output(&["inspect", "--json", COMPLETE], 0);
    assert_metadata(&list, &imported, "list");
    assert_eq!(list["controllers"], imported["controllers"]);

    for (index, address) in ["01", "04", "17"].into_iter().enumerate() {
        let detail = json_output(&["inspect", COMPLETE, address, "--json"], 0);
        assert_metadata(&detail, &imported, "observed");
        assert_eq!(detail["controller"]["address"], address);
        assert_eq!(detail["controller"], imported["controllers"][index]);
    }
    let steering = &list["controllers"][1];
    assert_eq!(steering["read"], "listed_only");
    assert_eq!(steering["faults"]["state"], "unknown");
    let engine = &list["controllers"][0];
    assert!(engine.to_string().contains("26 °C"));
}

#[test]
fn text_list_and_detail_show_saved_evidence() {
    for (args, evidence) in [
        (
            &["inspect", COMPLETE][..],
            &["01", "Engine", "04", "Steering Angle", "17", "Instruments"][..],
        ),
        (
            &["inspect", COMPLETE, "01"],
            &["01", "Engine", "01234", "26 °C"],
        ),
        (
            &["inspect", COMPLETE, "04"],
            &[
                "04",
                "Steering Angle",
                "gateway entry only",
                "Faults: unread",
            ],
        ),
    ] {
        let output = run(args);
        assert_eq!(output.status.code(), Some(0), "{args:?}");
        assert!(output.stderr.is_empty(), "{args:?}");
        let stdout = String::from_utf8(output.stdout).unwrap();
        for item in evidence {
            assert!(stdout.contains(item), "{args:?}: {stdout}");
        }
    }
}

#[test]
fn saved_fault_details_preserve_freeze_frame_groups_and_order() {
    let output = run(&["inspect", COMPLETE, "01"]);
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stderr.is_empty());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(
        text.contains(concat!(
            "  01234 SIM temperature signal\n",
            "    008 - Implausible Signal\n",
            "    Status: 01101000\n",
            "    Freeze frame\n",
            "      Fault Status: 01101000\n",
            "      Fault Priority: 3\n",
            "      Temperature: 24 °C\n",
            "      Temperature: 26 °C\n",
            "    Freeze frame\n",
            "      0.0 km/h\n",
            "  24567 SIM sensor response\n",
        )),
        "{text}"
    );

    let detail = json_output(&["inspect", "--json", COMPLETE, "01"], 0);
    assert_eq!(detail["schema_version"], 1);
    assert_eq!(detail["outcome"], "observed");
    let faults = &detail["controller"]["faults"];
    assert_eq!(faults["state"], "read");
    let records = faults["records"].as_array().unwrap();
    assert_eq!(records.len(), 2);
    assert_eq!(records[0]["code"], "01234");
    assert_eq!(records[0]["description"], "SIM temperature signal");
    assert_eq!(records[0]["details"], json!(["008 - Implausible Signal"]));
    assert_eq!(records[0]["status"], "01101000");
    assert_eq!(
        records[0]["freeze_frames"],
        json!([
            [
                {"name": "Fault Status", "value": "01101000"},
                {"name": "Fault Priority", "value": "3"},
                {"name": "Temperature", "value": "24 °C"},
                {"name": "Temperature", "value": "26 °C"}
            ],
            [{"name": "", "value": "0.0 km/h"}]
        ])
    );
    assert_eq!(records[1]["code"], "24567");
}

#[test]
fn partial_file_keeps_whole_scan_warnings_and_address_width() {
    let imported = json_output(&["import", "--json", PARTIAL], 1);
    let list = json_output(&["inspect", "--json", PARTIAL], 1);
    assert_metadata(&list, &imported, "list");
    assert_eq!(list["complete"], false);
    assert_eq!(
        list["warnings"],
        json!(["Duplicate controller section 17", "Missing end of scan"])
    );
    assert_eq!(list["controllers"], imported["controllers"]);
    assert_eq!(list["controllers"].as_array().unwrap().len(), 3);

    for (address, canonical, name) in [
        ("0a", "0A", "SIM Short"),
        ("000a", "000A", "SIM Long"),
        ("17", "17", "SIM Instruments"),
    ] {
        let detail = json_output(&["inspect", "--json", "--", PARTIAL, address], 1);
        assert_metadata(&detail, &imported, "observed");
        assert_eq!(detail["address"], canonical);
        let record = imported["controllers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["address"] == canonical)
            .unwrap();
        assert_eq!(detail["controller"], *record);
        assert_eq!(detail["controller"]["name"], name);
    }

    let text = run(&["inspect", PARTIAL, "000a"]);
    assert_eq!(text.status.code(), Some(1));
    assert!(text.stderr.is_empty());
    let stdout = String::from_utf8(text.stdout).unwrap();
    assert!(stdout.contains("000A") && stdout.contains("SIM Long"));
    assert!(stdout.contains("Missing end of scan"));
}

#[test]
fn planned_only_and_absent_are_distinct_and_keep_the_file_status() {
    let imported = json_output(&["import", "--json", PARTIAL], 1);
    let planned = json_output(&["inspect", "--json", PARTIAL, "000b"], 1);
    assert_metadata(&planned, &imported, "planned_only");
    assert_eq!(planned["address"], "000B");
    assert!(planned["controller"].is_null());

    let imported = json_output(&["import", "--json", COMPLETE], 0);
    let absent = json_output(&["inspect", "--json", COMPLETE, "0b"], 1);
    assert_metadata(&absent, &imported, "absent");
    assert_eq!(absent["address"], "0B");
    assert!(absent["controller"].is_null());

    for (path, address, finding) in [
        (PARTIAL, "000b", "000B: planned only"),
        (COMPLETE, "0b", "0B: absent"),
    ] {
        let output = run(&["inspect", path, address]);
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stderr.is_empty());
        let message = String::from_utf8(output.stdout).unwrap();
        assert!(message.contains(finding), "{message}");
    }
}

#[test]
fn interrupted_list_returns_empty_observations_and_warnings() {
    let imported = json_output(&["import", "--json", INTERRUPTED], 1);
    let list = json_output(&["inspect", "--json", INTERRUPTED], 1);
    assert_metadata(&list, &imported, "list");
    assert_eq!(list["controllers"], json!([]));
    assert!(
        list["warnings"]
            .as_array()
            .unwrap()
            .contains(&json!("Gateway discovery failed"))
    );
}

#[test]
fn usage_errors_take_precedence_over_file_errors() {
    for (args, diagnostic) in [
        (&["inspect"][..], "Usage"),
        (&["inspect", MISSING, "01", "17"], "Usage"),
        (&["inspect", MISSING, "--bad"], "Usage"),
        (&["inspect", "--json", MISSING, "--json"], "Usage"),
        (&["inspect", MISSING, "A"], "address"),
        (&["inspect", MISSING, "00A"], "address"),
        (&["inspect", MISSING, "0000A"], "address"),
        (&["inspect", MISSING, "0G"], "address"),
        (&["inspect", MISSING, " 01 "], "address"),
        (&["inspect", MISSING, "0x0A"], "address"),
        (&["inspect", MISSING, "--", "--json"], "address"),
    ] {
        let output = run(args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(diagnostic), "{args:?}: {stderr}");
    }

    for path in [MISSING, "Cargo.toml"] {
        let output = run(&["inspect", "--json", path, "01"]);
        assert_eq!(output.status.code(), Some(1), "{path}");
        assert!(output.stdout.is_empty(), "{path}");
        assert!(!output.stderr.is_empty(), "{path}");
    }
}
