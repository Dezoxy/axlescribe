use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

const FIXTURE: &str = "tests/fixtures/sim-optical-report.txt";
const INPUT: &str = include_str!("fixtures/sim-optical-report.txt");

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        loop {
            let path = std::env::temp_dir().join(format!(
                "axlescribe-optical-report-{}-{}",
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

    fn input(&self, bytes: &[u8]) -> PathBuf {
        let path = self.0.join("input report.txt");
        fs::write(&path, bytes).unwrap();
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn inspect() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_axlescribe"));
    command.arg("inspect-optical-report");
    command
}

fn assert_status(output: &Output, code: i32) {
    assert_eq!(
        output.status.code(),
        Some(code),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn assert_error(output: &Output, code: i32) {
    assert_status(output, code);
    assert!(output.stdout.is_empty());
    assert!(!output.stderr.is_empty());
}

fn read_json(path: &Path, code: i32) -> Value {
    let output = inspect().arg(path).arg("--json").output().unwrap();
    assert_status(&output, code);
    assert!(output.stderr.is_empty());
    serde_json::from_slice(&output.stdout).expect("a JSON optical bus report")
}

#[test]
fn standard_report_preserves_the_printed_observations_and_controller_labels() {
    let report = read_json(Path::new(FIXTURE), 0);
    assert_eq!(report["schema_version"], 1);
    assert_eq!(report["source"], "vcds_optical_bus_report");
    assert_eq!(report["mode"], "Standard");
    assert_eq!(report["complete"], true);
    assert_eq!(report["controller_part_number"], "SIM-OPTICAL-001");
    assert_eq!(report["component_version"], "SIM optical gateway v1");
    assert_eq!(report["warnings"], json!([]));
    assert_eq!(
        report["rows"],
        json!([
            {"controller": "19-SIM Gateway", "electrical": "OK", "optical": "OK"},
            {"controller": "07-SIM Head Unit", "electrical": "OK", "optical": "ERROR"},
            {"controller": "0E-SIM Media Player", "electrical": "ERROR", "optical": "OK"},
            {"controller": "SIM Unnumbered Module", "electrical": "ERROR", "optical": "ERROR"}
        ])
    );

    let output = inspect().arg(FIXTURE).output().unwrap();
    assert_status(&output, 0);
    assert!(output.stderr.is_empty());
    let text = String::from_utf8(output.stdout).unwrap();
    for evidence in ["Standard", "SIM-OPTICAL-001", "SIM optical gateway v1"] {
        assert!(text.contains(evidence), "{text}");
    }
    assert!(
        text.lines().any(|line| {
            line.contains("07-SIM Head Unit") && line.contains("OK") && line.contains("ERROR")
        }),
        "{text}"
    );
}

#[test]
fn malformed_rows_keep_surrounding_observations_and_report_physical_line() {
    let scratch = Scratch::new();
    let malformed = INPUT.replace(
        "0E-SIM Media Player     ERROR                   OK",
        "0E-SIM Media Player     ERROR",
    );
    let input = scratch.input(malformed.as_bytes());
    let report = read_json(&input, 1);
    assert_eq!(report["complete"], false);
    let rows = report["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[1]["controller"], "07-SIM Head Unit");
    assert_eq!(rows[2]["controller"], "SIM Unnumbered Module");
    let warnings = report["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].as_str().unwrap().contains("line 9"), "{report}");
}

#[test]
fn exports_match_stdout_and_refuse_to_replace_existing_output() {
    let scratch = Scratch::new();
    for (name, flags) in [("report.txt", &[][..]), ("report.json", &["--json"][..])] {
        let stdout = inspect().arg(FIXTURE).args(flags).output().unwrap();
        assert_status(&stdout, 0);
        assert!(stdout.stderr.is_empty());
        assert!(!stdout.stdout.is_empty());

        let destination = scratch.0.join(name);
        let save = || {
            inspect()
                .arg(FIXTURE)
                .args(flags)
                .arg("--output")
                .arg(&destination)
                .output()
                .unwrap()
        };
        let output = save();
        assert_status(&output, 0);
        assert!(output.stdout.is_empty());
        assert!(output.stderr.is_empty());
        assert_eq!(fs::read(&destination).unwrap(), stdout.stdout);

        fs::write(&destination, b"existing report").unwrap();
        assert_error(&save(), 1);
        assert_eq!(fs::read(&destination).unwrap(), b"existing report");
    }
}

#[test]
fn invalid_input_wrong_mode_and_usage_produce_no_artifact() {
    let scratch = Scratch::new();
    let destination = scratch.0.join("report.json");
    let unsupported = INPUT.replace("Standard", "3dB Attenuation");
    for input in ["SIM unrelated file\n", unsupported.as_str()] {
        let input = scratch.input(input.as_bytes());
        let output = inspect()
            .arg(input)
            .arg("--json")
            .arg("--output")
            .arg(&destination)
            .output()
            .unwrap();
        assert_error(&output, 1);
        assert!(!destination.exists());
    }

    for args in [
        &[][..],
        &[FIXTURE, "--json", "--json"],
        &[FIXTURE, "--output"],
        &[FIXTURE, "--unsupported"],
        &[FIXTURE, "another.txt"],
    ] {
        let output = inspect().args(args).output().unwrap();
        assert_error(&output, 2);
        assert!(
            String::from_utf8_lossy(&output.stderr)
                .contains("Usage: axlescribe inspect-optical-report"),
            "{args:?}"
        );
    }
    assert!(!destination.exists());
}
