use axlescribe::{
    autoscan,
    report::{FaultRead, Field},
    workshop_html,
};

const SCAN: &[u8] = include_bytes!("fixtures/sim-autoscan.txt");

#[test]
fn complete_report_preserves_the_visible_observations() {
    let report = autoscan::parse(SCAN).unwrap();
    let html = workshop_html::render(&report, None).to_string();

    assert!(html.starts_with("<!doctype html>"));
    assert!(html.ends_with("</html>\n"));
    for evidence in [
        "Source: VCDS Auto-Scan (saved file)",
        "Report: complete",
        "VIN: SIM00000000000001",
        "License plate: SIM-001",
        "Chassis: SIM-8U",
        "Scan list: 01 04 17",
        "01 Engine (SIM)",
        "Part number: SIM-ENG-1",
        "Labels: SIM.clb",
        "Subsystem 1",
        "Part number: SIM-SUB",
        "01234 SIM temperature signal",
        "P1234 00 [101] - Intermittent",
        "Freeze frame",
        "Temperature: 24 °C",
        "Temperature: 26 °C",
        "04 Steering Angle",
        "Faults: unread",
        "17 Instruments",
        "Faults: none reported",
    ] {
        assert!(html.contains(evidence), "missing {evidence:?}");
    }
}

#[test]
fn partial_fault_list_still_displays_its_observed_records() {
    let mut report = autoscan::parse(SCAN).unwrap();
    report.complete = false;
    report.warnings.push("SIM interrupted read".into());
    let engine = &mut report.controllers[0];
    let FaultRead::Read(records) = std::mem::take(&mut engine.faults) else {
        panic!("fixture should have a read fault list");
    };
    engine.faults = FaultRead::Partial(records);

    let html = workshop_html::render(&report, None).to_string();
    assert!(html.contains("Report: incomplete"));
    assert!(html.contains("Warning: SIM interrupted read"));
    assert!(html.contains("Fault list incomplete\n  01234 SIM temperature signal"));
    assert!(html.contains("Faults: unread"));
    assert!(html.contains("Faults: none reported"));
}

#[test]
fn report_strings_are_escaped_inside_static_html() {
    let untrusted = "</pre><script>alert(\"é\")</script>&'";
    let escaped = "&lt;/pre&gt;&lt;script&gt;alert(&quot;é&quot;)&lt;/script&gt;&amp;&#39;";
    let mut report = autoscan::parse(SCAN).unwrap();
    report.vin = Some(untrusted.into());
    report.warnings.push(untrusted.into());
    let engine = &mut report.controllers[0];
    engine.name = untrusted.into();
    let FaultRead::Read(records) = &mut engine.faults else {
        panic!("fixture should have a read fault list");
    };
    records[0].freeze_frames[0].push(Field {
        name: untrusted.into(),
        value: untrusted.into(),
    });

    let html = workshop_html::render(&report, Some(untrusted)).to_string();
    assert_eq!(html.matches(escaped).count(), 6);
    assert!(!html.contains("<script"));
    assert!(html.contains("default-src 'none'"));
}
