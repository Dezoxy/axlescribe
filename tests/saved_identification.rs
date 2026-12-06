use axlescribe::{autoscan::parse, compare::compare};
use serde_json::{Value, json};
use std::process::Command;

const PATH: &str = "tests/fixtures/saved-identification.txt";
const SCAN: &str = include_str!("fixtures/saved-identification.txt");

fn run(args: &[&str]) -> Vec<u8> {
    let output = Command::new(env!("CARGO_BIN_EXE_axlescribe"))
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success() && output.stderr.is_empty(),
        "{args:?}: {output:?}"
    );
    output.stdout
}

#[test]
fn import_and_inspect_json_preserve_saved_identification() {
    let report: Value = serde_json::from_slice(&run(&["import", "--json", PATH])).unwrap();
    let detail: Value = serde_json::from_slice(&run(&["inspect", "--json", PATH, "01"])).unwrap();
    assert_eq!(report["schema_version"], 1);
    assert_eq!(detail["schema_version"], 1);
    assert_eq!(report["complete"], true);

    let controllers = report["controllers"].as_array().unwrap();
    let engine = &controllers[0];
    assert_eq!(detail["controller"], *engine);
    assert_eq!(engine["name"], "SIM Engine");
    assert_eq!(engine["identification"]["part_number"], "SIM-ENGINE-SW");
    assert_eq!(engine["identification"]["hardware_number"], "SIM-ENGINE-HW");
    assert_eq!(
        engine["identification"]["system_name"],
        "SIM Engine Component"
    );
    assert_eq!(engine["identification"]["odx_name"], "EV_SIM_ENGINE 000001");
    assert!(engine["identification"]["software_version"].is_null());
    assert!(engine["identification"]["hardware_version"].is_null());
    assert_eq!(engine["serial_number"], "SIM-ENGINE-SERIAL");
    assert_eq!(engine["faults"]["records"][0]["code"], "01234");
    assert_eq!(
        engine["faults"]["records"][0]["freeze_frames"],
        json!([[
            {"name": "Serial number", "value": "SIM-FAULT-SERIAL"},
            {"name": "ROD", "value": "EV_SIM_FAULT.rod"},
        ]])
    );
    assert_eq!(
        engine["saved_identification"],
        json!({
            "label": "SIM-ENGINE.clb|SIM-SELECTOR",
            "rod": "EV_SIM_ENGINE.rod",
            "revision": "SIM-ENGINE-REV",
            "subsystems": [
                {
                    "number": "009",
                    "part_number": "SIM-CHILD-SW",
                    "hardware_number": "SIM-CHILD-HW",
                    "label": "SIM-CHILD.clb",
                    "component": "SIM Child Component",
                    "revision": "SIM-CHILD-REV",
                    "serial_number": "SIM-CHILD-SERIAL",
                    "asam_dataset": "EV_SIM_CHILD 000029",
                    "rod": "EV_SIM_CHILD.rod",
                },
                {
                    "number": "002",
                    "part_number": "SIM-LEGACY",
                    "label": "None",
                    "component": "SIM Legacy Component",
                    "rod": "---",
                },
                {"number": "010", "component": "SIM Inline Component"},
            ],
        })
    );

    let gateway = &controllers[1];
    assert_eq!(gateway["read"], "listed_only");
    assert_eq!(gateway["faults"], json!({"state": "unknown"}));
    assert!(gateway.get("saved_identification").is_none());
    let instruments = &controllers[2];
    assert_eq!(
        instruments["identification"]["part_number"],
        "SIM-INSTRUMENTS"
    );
    assert!(instruments["identification"]["hardware_number"].is_null());
    assert!(instruments["identification"]["odx_name"].is_null());
    assert!(instruments.get("saved_identification").is_none());
    let unknown = &controllers[3];
    assert_eq!(unknown["address"], "7F");
    assert_eq!(unknown["read"], "responded");
    assert_eq!(
        unknown["saved_identification"],
        json!({
            "label": "---",
            "revision": "---",
            "rod": "None",
            "subsystems": [{"number": "008", "part_number": "---"}],
        })
    );
}

#[test]
fn import_and_inspect_text_include_identification_in_source_order() {
    for args in [&["import", PATH][..], &["inspect", PATH, "01"]] {
        let output = String::from_utf8(run(args)).unwrap();
        let mut previous = 0;
        for value in [
            "SIM-ENGINE.clb|SIM-SELECTOR",
            "Subsystem 009",
            "Subsystem 002",
            "Subsystem 010",
        ] {
            let at = output
                .find(value)
                .unwrap_or_else(|| panic!("{value} absent in {output}"));
            assert!(at > previous, "{value} out of order in {output}");
            previous = at;
        }
        for value in [
            "SIM-ENGINE-REV",
            "EV_SIM_ENGINE.rod",
            "SIM-CHILD-SW",
            "SIM-CHILD-HW",
            "SIM-CHILD.clb",
            "SIM Child Component",
            "SIM-CHILD-REV",
            "SIM-CHILD-SERIAL",
            "EV_SIM_CHILD 000029",
            "EV_SIM_CHILD.rod",
            "SIM Legacy Component",
            "SIM Inline Component",
        ] {
            assert!(output.contains(value), "{value} absent in {output}");
        }
        assert!(!output.contains("SIM-MALFORMED"));
    }
}

#[test]
fn interrupted_reports_keep_partial_identification() {
    let partial = SCAN
        .split_once("   Component: SIM Child Component")
        .unwrap()
        .0;
    let report = parse(partial.as_bytes()).unwrap();
    let report = serde_json::to_value(report).unwrap();
    assert_eq!(report["complete"], false);
    let engine = &report["controllers"][0];
    assert_eq!(engine["read"], "incomplete");
    assert_eq!(engine["faults"], json!({"state": "unknown"}));
    assert_eq!(
        engine["saved_identification"]["subsystems"],
        json!([{
            "number": "009",
            "part_number": "SIM-CHILD-SW",
            "hardware_number": "SIM-CHILD-HW",
            "label": "SIM-CHILD.clb",
        }])
    );
}

#[test]
fn saved_identification_changes_do_not_affect_comparison() {
    let changed = SCAN
        .replace("SIM-ENGINE.clb|SIM-SELECTOR", "SIM-ALTERNATE.clb")
        .replace("SIM-ENGINE-REV", "SIM-ENGINE-ALT-REV")
        .replace("EV_SIM_ENGINE.rod", "EV_SIM_ALTERNATE.rod")
        .replace("SIM-CHILD-", "SIM-ALTERNATE-CHILD-");
    let before = parse(SCAN.as_bytes()).unwrap();
    let after = parse(changed.as_bytes()).unwrap();
    assert_ne!(
        serde_json::to_value(&before).unwrap()["controllers"][0]["saved_identification"],
        serde_json::to_value(&after).unwrap()["controllers"][0]["saved_identification"]
    );
    let comparison = serde_json::to_value(compare(&before, &after).unwrap()).unwrap();
    let baseline = serde_json::to_value(compare(&before, &before).unwrap()).unwrap();
    assert_eq!(comparison, baseline);
    assert_eq!(comparison["controllers"][0]["faults"]["kind"], "compared");
}

#[test]
fn field_names_inside_component_and_dataset_values_remain_literal() {
    let component = "SIM Engine HW: descriptive text Labels: still component text";
    let dataset = "EV_SIM_ENGINE 000001 Labels: descriptive text HW: still dataset text";
    let changed = SCAN
        .replace("SIM Engine Component", component)
        .replace("EV_SIM_ENGINE 000001", dataset);
    let before = parse(SCAN.as_bytes()).unwrap();
    let after = parse(changed.as_bytes()).unwrap();
    let report = serde_json::to_value(&after).unwrap();
    let engine = &report["controllers"][0];
    let saved = &engine["saved_identification"];

    assert_eq!(engine["identification"]["system_name"], component);
    assert_eq!(engine["identification"]["odx_name"], dataset);
    assert_eq!(engine["identification"]["hardware_number"], "SIM-ENGINE-HW");
    assert_eq!(engine["serial_number"], "SIM-ENGINE-SERIAL");
    assert_eq!(saved["label"], "SIM-ENGINE.clb|SIM-SELECTOR");
    assert_eq!(saved["revision"], "SIM-ENGINE-REV");
    let child = &saved["subsystems"][0];
    assert_eq!(child["part_number"], "SIM-CHILD-SW");
    assert_eq!(child["hardware_number"], "SIM-CHILD-HW");
    assert_eq!(child["label"], "SIM-CHILD.clb");
    assert_eq!(child["revision"], "SIM-CHILD-REV");
    assert_eq!(child["serial_number"], "SIM-CHILD-SERIAL");

    let comparison = serde_json::to_value(compare(&before, &after).unwrap()).unwrap();
    let baseline = serde_json::to_value(compare(&before, &before).unwrap()).unwrap();
    assert_eq!(comparison, baseline);
}
