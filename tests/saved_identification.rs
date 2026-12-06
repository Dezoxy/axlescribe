use axlescribe::{autoscan::parse, compare::compare};
use serde_json::{Value, json};
use std::{fs, path::PathBuf, process::Command};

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
fn saved_coding_stays_with_its_printed_owner_through_comparison() {
    struct Scratch(PathBuf);
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    let path = std::env::temp_dir().join(format!(
        "axlescribe-saved-coding-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    let scratch = Scratch(path);
    let before = scratch.0.join("SIM before.txt");
    let after = scratch.0.join("SIM after.txt");
    let scan = SCAN
        .replace(
            "   ROD: EV_SIM_ENGINE.rod",
            "   ROD: EV_SIM_ENGINE.rod\n   Coding: 00aB12",
        )
        .replace(
            "   ROD: EV_SIM_CHILD.rod",
            "   ROD: EV_SIM_CHILD.rod\n   Coding: 000CdE",
        )
        .replace(
            "   Component: SIM Malformed Component",
            "   Coding: SIM-MALFORMED-CODING\n   Component: SIM Malformed Component",
        )
        .replace("   ROD: ---", "   ROD: ---\n   Coding: 000000")
        .replace(
            "       ROD: EV_SIM_FAULT.rod",
            "       ROD: EV_SIM_FAULT.rod\n       Coding: SIM-FAULT-CODING",
        );
    fs::write(&before, &scan).unwrap();
    fs::write(
        &after,
        scan.replace("00aB12", "00Ac12")
            .replace("000CdE", "000cde")
            .replace("Coding: 000000", "Coding: 00001"),
    )
    .unwrap();
    let before = before.to_str().unwrap();
    let after = after.to_str().unwrap();

    let imported: Value = serde_json::from_slice(&run(&["import", "--json", before])).unwrap();
    let inspected: Value =
        serde_json::from_slice(&run(&["inspect", "--json", before, "01"])).unwrap();
    assert_eq!(imported["schema_version"], 1);
    assert_eq!(inspected["schema_version"], 1);
    let engine = &imported["controllers"][0];
    assert_eq!(inspected["controller"], *engine);
    let saved = &engine["saved_identification"];
    assert_eq!(saved["coding"], "00aB12");
    assert_eq!(saved["subsystems"][0]["number"], "009");
    assert_eq!(saved["subsystems"][0]["coding"], "000CdE");
    assert_eq!(saved["subsystems"][1]["coding"], "000000");
    assert!(saved["subsystems"][2].get("coding").is_none());
    assert!(
        imported["controllers"][2]
            .get("saved_identification")
            .is_none()
    );
    assert_eq!(
        engine["faults"]["records"][0]["freeze_frames"][0][2],
        json!({"name": "Coding", "value": "SIM-FAULT-CODING"})
    );

    for args in [&["import", before][..], &["inspect", before, "01"]] {
        let text = String::from_utf8(run(args)).unwrap();
        assert!(text.contains("\n  Coding: 00aB12\n"), "{text}");
        assert!(text.contains("\n    Coding: 000CdE\n"), "{text}");
        assert!(!text.contains("SIM-MALFORMED-CODING"), "{text}");
        assert!(text.contains("Coding: SIM-FAULT-CODING"), "{text}");
    }

    let text = String::from_utf8(run(&["compare", before, after])).unwrap();
    assert!(text.contains("Coding changed: 00aB12 (before), 00Ac12 (after)"));
    let child = text
        .find("Subsystem 009 coding changed: 000CdE (before), 000cde (after)")
        .unwrap();
    let legacy = text
        .find("Subsystem 002 coding changed: 000000 (before), 00001 (after)")
        .unwrap();
    assert!(child < legacy, "{text}");
    let compare_json = || -> Value {
        serde_json::from_slice(&run(&["compare", "--json", before, after])).unwrap()
    };
    let baseline: Value =
        serde_json::from_slice(&run(&["compare", "--json", before, before])).unwrap();
    let mut changed = compare_json();
    assert_eq!(
        changed["controllers"][0]
            .as_object_mut()
            .unwrap()
            .remove("coding_change"),
        Some(json!({"before": "00aB12", "after": "00Ac12"}))
    );
    assert_eq!(changed["schema_version"], 1);
    assert_eq!(
        changed["controllers"][0]
            .as_object_mut()
            .unwrap()
            .remove("subsystem_coding_changes"),
        Some(json!([
            {"number": "009", "before": "000CdE", "after": "000cde"},
            {"number": "002", "before": "000000", "after": "00001"},
        ]))
    );
    assert_eq!(changed, baseline);

    for replacement in ["", "Coding: n/A", "Coding: ---", "Coding: UNKNOWN"] {
        fs::write(after, scan.replace("Coding: 00aB12", replacement)).unwrap();
        assert_eq!(compare_json(), baseline, "{replacement}");
    }

    fs::write(after, scan.replace("000CdE", "000cde")).unwrap();
    let mut child_only = compare_json();
    assert_eq!(
        child_only["controllers"][0]
            .as_object_mut()
            .unwrap()
            .remove("subsystem_coding_changes"),
        Some(json!([{"number": "009", "before": "000CdE", "after": "000cde"}]))
    );
    assert_eq!(child_only, baseline);

    fs::write(after, scan.replace("00aB12", "000000")).unwrap();
    assert_eq!(
        compare_json()["controllers"][0]["coding_change"],
        json!({"before": "00aB12", "after": "000000"})
    );

    fs::write(
        after,
        scan.replace("00aB12", "00Ac12")
            .replace("000CdE", "000cde")
            .replace("SIM-ENGINE-SW", "SIM-DIFFERENT-ENGINE"),
    )
    .unwrap();
    let conflict = compare_json();
    assert_eq!(
        conflict["controllers"][0]["faults"]["kind"],
        "identity_changed"
    );
    assert!(conflict["controllers"][0].get("coding_change").is_none());
    assert!(
        conflict["controllers"][0]
            .get("subsystem_coding_changes")
            .is_none()
    );
}

#[test]
fn subsystem_coding_requires_unique_numbers_and_compatible_identity() {
    let before = SCAN.replace("   ROD: EV_SIM_CHILD.rod", "   Coding: 0Aa");
    let after = before.replace("Coding: 0Aa", "Coding: 0aa");
    let duplicate = after.replace(
        "1 Fault Found:",
        "   Subsystem 009 - Component: SIM Duplicate\n1 Fault Found:",
    );
    let placeholder = before.replace("SIM-CHILD-SW", "---");
    let cases = [
        (
            "literal number differs",
            before.clone(),
            after.replace("009 -", "9 -"),
        ),
        (
            "duplicate in before",
            duplicate.replace("Coding: 0aa", "Coding: 0Aa"),
            after.clone(),
        ),
        ("duplicate in after", before.clone(), duplicate),
        (
            "conflicting part despite matching hardware and serial",
            before.clone(),
            after.replace("SIM-CHILD-SW", "SIM-OTHER-SW"),
        ),
        (
            "conflicting hardware despite matching part and serial",
            before.clone(),
            after.replace("SIM-CHILD-HW", "SIM-OTHER-HW"),
        ),
        (
            "conflicting serial despite matching part and hardware",
            before.clone(),
            after.replace("SIM-CHILD-SERIAL", "SIM-OTHER-SERIAL"),
        ),
        (
            "shared placeholder and absent identifiers",
            placeholder
                .replace("    HW: SIM-CHILD-HW", "")
                .replace("    Serial number: SIM-CHILD-SERIAL", ""),
            placeholder
                .replace("    HW: SIM-CHILD-HW", "")
                .replace("    Serial number: SIM-CHILD-SERIAL", "")
                .replace("Coding: 0Aa", "Coding: 0aa"),
        ),
        (
            "missing coding",
            before.clone(),
            after.replace("   Coding: 0aa\n", ""),
        ),
        (
            "placeholder coding",
            before.clone(),
            after.replace("Coding: 0aa", "Coding: n/A"),
        ),
    ];
    for (reason, before, after) in cases {
        let before = parse(before.as_bytes()).unwrap();
        let after = parse(after.as_bytes()).unwrap();
        let comparison = serde_json::to_value(compare(&before, &after).unwrap()).unwrap();
        assert!(
            comparison["controllers"][0]
                .get("subsystem_coding_changes")
                .is_none(),
            "{reason}: {comparison}"
        );
    }

    let before = parse(before.as_bytes()).unwrap();
    let after = after
        .replace("SIM-CHILD-SW", "---")
        .replace("    HW: SIM-CHILD-HW", "");
    let after = parse(after.as_bytes()).unwrap();
    let comparison = serde_json::to_value(compare(&before, &after).unwrap()).unwrap();
    assert_eq!(
        comparison["controllers"][0]["subsystem_coding_changes"],
        json!([{"number": "009", "before": "0Aa", "after": "0aa"}])
    );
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
