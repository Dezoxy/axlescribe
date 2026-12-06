use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

const COMPLETE: &str = "tests/fixtures/sim-classic-block-map.csv";
const HEADER: &str =
    "Group,Field 1,Data type,Field 2,Data type,Field 3,Data type,Field 4,Data type,";

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        loop {
            let path = std::env::temp_dir().join(format!(
                "axlescribe-block-map-{}-{}",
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
        let path = self.0.join("input map.csv");
        fs::write(&path, bytes).unwrap();
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn inspect(path: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_axlescribe"));
    command.arg("inspect-block-map").arg(path);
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
    let output = inspect(path).arg("--json").output().unwrap();
    assert_status(&output, code);
    assert!(output.stderr.is_empty());
    serde_json::from_slice(&output.stdout).expect("a JSON block-map report")
}

#[test]
fn complete_report_preserves_the_classic_csv_fields() {
    let path = Path::new(COMPLETE);
    let report = read_json(path, 0);
    assert_eq!(report["schema_version"], 1);
    assert_eq!(report["source"], "vcds_classic_measuring_block_csv");
    assert_eq!(report["controller"], "SIM-CLASSIC-001  ---  SIM Controller");
    assert_eq!(
        report["date"],
        json!(["Sunday", "6", "December", "2026", "12:34:56"])
    );
    assert_eq!(report["complete"], true);
    assert_eq!(report["warnings"], json!([]));
    assert_eq!(
        report["groups"],
        json!([
            {
                "group": "1",
                "fields": [
                    {"value": "0 /min", "data_type": "RPM"},
                    {"value": "0 /min", "data_type": "RPM"},
                    {"value": "", "data_type": "Load"},
                    {"value": "    0000", "data_type": "Bin. Bits"}
                ]
            },
            {
                "group": "2",
                "fields": [{"value": "  SIM free text  ", "data_type": ""}]
            }
        ])
    );

    let output = inspect(path).output().unwrap();
    assert_status(&output, 0);
    assert!(output.stderr.is_empty());
    let text = String::from_utf8(output.stdout).unwrap();
    for evidence in [
        "Report: complete",
        "SIM-CLASSIC-001",
        "12:34:56",
        "0 /min",
        "0000",
        "SIM free text",
    ] {
        assert!(text.contains(evidence), "{text}");
    }
}

#[test]
fn partial_report_preserves_later_groups_and_uses_physical_line_numbers() {
    let scratch = Scratch::new();
    let input = scratch.input(
        format!(
            "\u{feff}SIM-001  ---  SIM Controller\r\nSunday,6,December,2026,12:34:56\r\n\r\n{HEADER}\r\n\
             007,\"SIM, \"\"quoted\"\"\r\nmultiline\",,\r\n\
             broken,missing type,\r\n\
             007,  SIM later  ,,\r\n"
        )
        .as_bytes(),
    );
    let report = read_json(&input, 1);
    assert_eq!(report["complete"], false);
    assert_eq!(
        report["groups"],
        json!([
            {"group": "007", "fields": [{"value": "SIM, \"quoted\"\r\nmultiline", "data_type": ""}]},
            {"group": "007", "fields": [{"value": "  SIM later  ", "data_type": ""}]}
        ])
    );
    let warnings = report["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].as_str().unwrap().contains("line 7"), "{report}");

    let output = inspect(&input).output().unwrap();
    assert_status(&output, 1);
    assert!(output.stderr.is_empty());
    let text = String::from_utf8(output.stdout).unwrap();
    for evidence in ["Report: incomplete", "line 7", "SIM later"] {
        assert!(text.contains(evidence), "{text}");
    }
}

#[test]
fn windows_1252_can_preserve_non_ascii_values() {
    let scratch = Scratch::new();
    let mut bytes = format!(
        "SIM-001  ---  SIM Controller\r\nSunday,6,December,2026,12:34:56\r\n\r\n{HEADER}\r\n1,SIM "
    )
    .into_bytes();
    bytes.extend_from_slice(b"20 \xb0C \x96 warm,Temperature,\r\n");

    let report = read_json(&scratch.input(&bytes), 0);
    assert_eq!(
        report["groups"][0]["fields"][0]["value"],
        "SIM 20 °C – warm"
    );
}

#[test]
fn exports_match_stdout_and_refuse_to_replace_existing_output() {
    let scratch = Scratch::new();
    let partial = scratch.input(
        format!(
            "SIM-001  ---  SIM Controller\nSunday,6,December,2026,12:34:56\n\n{HEADER}\n\
             malformed\n1,SIM later,,\n"
        )
        .as_bytes(),
    );
    for (input, status) in [(Path::new(COMPLETE), 0), (partial.as_path(), 1)] {
        for (format, flag) in [("text", &[][..]), ("json", &["--json"][..])] {
            let stdout = inspect(input).args(flag).output().unwrap();
            assert_status(&stdout, status);
            assert!(stdout.stderr.is_empty());
            assert!(!stdout.stdout.is_empty());

            let destination = scratch.0.join(format!("report {status} {format}"));
            let export = || {
                inspect(input)
                    .args(flag)
                    .arg("--output")
                    .arg(&destination)
                    .output()
                    .unwrap()
            };
            let saved = export();
            assert_status(&saved, status);
            assert!(saved.stdout.is_empty());
            assert!(saved.stderr.is_empty());
            assert_eq!(fs::read(&destination).unwrap(), stdout.stdout);

            fs::write(&destination, b"existing report").unwrap();
            assert_error(&export(), 1);
            assert_eq!(fs::read(destination).unwrap(), b"existing report");
        }
    }
}

#[test]
fn fatal_inputs_produce_no_report_and_invalid_arguments_use_exit_two() {
    let scratch = Scratch::new();
    let unrecognized = scratch.input(b"SIM unrelated CSV,not a block map\n");
    let unreadable = scratch.0.join("missing.csv");
    let destination = scratch.0.join("report.json");
    for input in [&unrecognized, &unreadable] {
        assert_error(&inspect(input).arg("--json").output().unwrap(), 1);
        let output = inspect(input)
            .arg("--json")
            .arg("--output")
            .arg(&destination)
            .output()
            .unwrap();
        assert_error(&output, 1);
        assert!(!destination.exists());
    }
    let extra_args = [
        &[][..],
        &[COMPLETE, "--output"],
        &[COMPLETE, "--json", "--json"],
        &[COMPLETE, "--unsupported"],
        &[COMPLETE, "another.csv"],
    ];
    for args in extra_args {
        let output = Command::new(env!("CARGO_BIN_EXE_axlescribe"))
            .arg("inspect-block-map")
            .args(args)
            .output()
            .unwrap();
        assert_error(&output, 2);
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("Usage: axlescribe inspect-block-map"),
            "{args:?}"
        );
    }
}
