use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        loop {
            let path = std::env::temp_dir().join(format!(
                "axlescribe-record-log-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("could not make {}: {error}", path.display()),
            }
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn command() -> Command {
    Command::new(env!("CARGO_BIN_EXE_axlescribe"))
}

fn record(path: &Path) -> Output {
    command()
        .args(["--sim", "--record-log"])
        .arg(path)
        .output()
        .unwrap()
}

fn assert_status(output: &Output, code: i32) {
    assert_eq!(
        output.status.code(),
        Some(code),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn assert_record_status(output: &Output, code: i32) {
    assert_status(output, code);
    assert!(output.stdout.is_empty());
    assert_eq!(output.stderr.is_empty(), code == 0);
}

#[test]
fn records_a_deterministic_replayable_simulated_session() {
    let scratch = Scratch::new();
    let first = scratch.0.join("sim measurements.csv");
    let second = scratch.0.join("second.csv");
    assert_record_status(&record(&first), 0);
    assert_record_status(&record(&second), 0);
    assert_eq!(fs::read(&first).unwrap(), fs::read(&second).unwrap());

    let output = command()
        .arg("replay-log")
        .arg(&first)
        .arg("--json")
        .output()
        .unwrap();
    assert_status(&output, 0);
    assert!(output.stderr.is_empty());

    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["schema_version"], 1);
    assert_eq!(report["complete"], true);
    assert_eq!(report["warnings"], json!([]));
    let sections = report["sections"].as_array().unwrap();
    assert_eq!(sections.len(), 1);
    let section = &sections[0];
    assert_eq!(
        section["signals"],
        json!([
            {"id": "SIM-RPM", "name": "SIM Engine Speed", "unit": "/min"},
            {"id": "SIM-COOLANT", "name": "SIM Coolant Temperature", "unit": "°C"}
        ])
    );
    assert_eq!(section["untimed"], json!([]));
    let readings = section["readings"].as_array().unwrap();
    let timeline: Vec<_> = readings
        .iter()
        .map(|reading| reading["time"].as_str().unwrap())
        .collect();
    assert_eq!(
        timeline,
        ["0.0", "0.5", "1.0", "1.5", "2.0", "2.5", "3.0", "3.5"]
    );
    assert_eq!(readings[0]["signal"], 1);
    assert_eq!(readings[0]["value"], "800");
    assert_eq!(readings[2]["value"], "950");
    assert_eq!(readings[5]["signal"], 2);
    assert_eq!(readings[5]["value"], Value::Null);
    assert_eq!(readings[7]["value"], "75");
}

#[test]
fn refuses_existing_destinations_and_missing_parents() {
    let scratch = Scratch::new();
    let existing = scratch.0.join("original.csv");
    let alias = scratch.0.join("alias.csv");
    fs::write(&existing, b"existing content").unwrap();
    fs::hard_link(&existing, &alias).unwrap();

    assert_record_status(&record(&existing), 1);
    assert_record_status(&record(&alias), 1);
    assert_eq!(fs::read(&existing).unwrap(), b"existing content");
    assert_eq!(fs::read(&alias).unwrap(), b"existing content");

    let missing_parent = scratch.0.join("missing");
    assert_record_status(&record(&missing_parent.join("session.csv")), 1);
    assert!(!missing_parent.exists());
}

#[test]
fn requires_simulation_and_rejects_scan_options_and_missing_paths() {
    let scratch = Scratch::new();
    let destination = scratch.0.join("session.csv");
    assert_record_status(
        &command()
            .arg("--record-log")
            .arg(&destination)
            .output()
            .unwrap(),
        2,
    );
    assert_record_status(
        &command().args(["--sim", "--record-log"]).output().unwrap(),
        2,
    );

    for flags in [
        &["--json"][..],
        &["--list-modules"],
        &["--module", "01"],
        &["--extended-session"],
        &["--supported-codes"],
    ] {
        let output = command()
            .args(["--sim", "--record-log"])
            .arg(&destination)
            .args(flags)
            .output()
            .unwrap();
        assert_record_status(&output, 2);
    }
    assert!(!destination.exists());
}
