use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

const FIXTURE: &str = "tests/fixtures/sim-hex-trace.txt";
const TRACE: &str = include_str!("fixtures/sim-hex-trace.txt");
const INPUT: &str =
    "handle_IOHIDDeviceIOHIDReportCallback input length=64 result=0x00000000 queued=1";

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        loop {
            let path = std::env::temp_dir().join(format!(
                "axlescribe-hex-trace-{}-{}",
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

    fn input(&self, bytes: impl AsRef<[u8]>) -> PathBuf {
        let path = self.0.join("input trace.txt");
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
    command.arg("inspect-hex-trace");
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

fn json_output(input: &Path) -> Output {
    inspect().arg(input).arg("--json").output().unwrap()
}

fn assert_error(output: &Output, code: i32, message: &str) {
    assert_status(output, code);
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(message), "{stderr}");
}

#[test]
fn complete_trace_reports_usb_outcomes_and_gaps_across_outputs() {
    let output = json_output(Path::new(FIXTURE));
    assert_status(&output, 0);
    assert!(output.stderr.is_empty());
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["schema_version"], 1);
    assert_eq!(report["source"], "wine_badraxusb_trace");
    assert_eq!(report["complete"], true);
    assert_eq!(report["warnings"], json!([]));
    assert_eq!(
        report["summary"],
        json!({
            "opens": 2, "removals": 1, "inputs": 4, "outputs": 2,
            "feature_reads": 1, "feature_writes": 1,
            "nonzero_results": 1, "queue_rejections": 1, "longest_input_gap_ms": 200
        })
    );

    let events = report["events"].as_array().unwrap();
    let expected = [
        (2, 1000, "open"),
        (3, 1005, "input"),
        (4, 1020, "output"),
        (5, 1030, "output"),
        (7, 1080, "feature_read"),
        (8, 1090, "feature_write"),
        (9, 1205, "input"),
        (10, 2000, "remove"),
        (11, 3000, "input"),
        (12, 4000, "open"),
        (13, 5000, "input"),
    ];
    assert_eq!(events.len(), expected.len());
    for (event, (line, timestamp, kind)) in events.iter().zip(expected) {
        assert_eq!(event["line"], line);
        assert_eq!(event["timestamp_ms"], timestamp);
        assert_eq!(event["kind"], kind);
        if line == 9 {
            assert_eq!(event["input_gap_ms"], 200);
        } else {
            assert!(event.get("input_gap_ms").is_none(), "{event}");
        }
    }
    assert_eq!(events[2]["result"], 0xe00002c5_u32);
    assert_eq!(events[4]["requested"], 64);
    assert_eq!(events[4]["returned"], 16);
    assert_eq!(events[5]["length"], 16);
    assert_eq!(events[6]["queued"], false);

    let output = inspect().arg(FIXTURE).output().unwrap();
    assert_status(&output, 0);
    assert!(output.stderr.is_empty());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("Longest measured input gap: 200 ms"));
    assert!(text.contains("0xE00002C5"));
    assert!(!text.contains("SIM unrelated content"));
}

#[test]
fn partial_trace_resets_gaps_and_exports_without_clobbering() {
    let scratch = Scratch::new();
    let trace = format!(
        "{TRACE}\
         4.900:001a:trace:badraxusb:iohid_device_set_output_report output length=16 result=0x00000000\n\
         6.000:004a:trace:badraxusb:{INPUT}\n\
         6.010:004a:trace:badraxusb:handle_IOHIDDeviceIOHIDReportCallback input length=64 result=0x00000000 queued=SIM-MALFORMED\n\
         7.000:004a:trace:badraxusb:{INPUT}\n\
         7.090:004a:trace:badraxusb:{INPUT}\n"
    );
    let input = scratch.input(trace);
    let output = json_output(&input);
    assert_status(&output, 1);
    assert!(output.stderr.is_empty());
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["complete"], false);
    assert_eq!(report["summary"]["longest_input_gap_ms"], 200);
    assert_eq!(report["summary"]["inputs"], 7);
    assert_eq!(
        report["warnings"],
        json!([
            {"line": 14, "message": "timestamp moved backwards"},
            {"line": 16, "message": "invalid USB trace queue status"}
        ])
    );
    let events = report["events"].as_array().unwrap();
    assert_eq!(events.len(), 15);
    assert_eq!(events[12]["line"], 15);
    assert!(events[12].get("input_gap_ms").is_none());
    assert_eq!(events[13]["line"], 17);
    assert!(events[13].get("input_gap_ms").is_none());
    assert_eq!(events[14]["line"], 18);
    assert_eq!(events[14]["input_gap_ms"], 90);
    assert!(!String::from_utf8_lossy(&output.stdout).contains("SIM-MALFORMED"));

    let destination = scratch.0.join("saved trace.json");
    let save = || {
        inspect()
            .arg(&input)
            .arg("--json")
            .arg("--output")
            .arg(&destination)
            .output()
            .unwrap()
    };
    let saved = save();
    assert_status(&saved, 1);
    assert!(saved.stdout.is_empty());
    assert!(saved.stderr.is_empty());
    assert_eq!(fs::read(&destination).unwrap(), output.stdout);

    fs::write(&destination, b"SIM existing trace").unwrap();
    let rejected = save();
    assert_status(&rejected, 1);
    assert!(rejected.stdout.is_empty());
    assert!(!rejected.stderr.is_empty());
    assert_eq!(fs::read(&destination).unwrap(), b"SIM existing trace");
}

#[test]
fn absent_input_pair_omits_summary_gap() {
    let scratch = Scratch::new();
    let input = scratch.input(format!("1.200:004a:trace:badraxusb:{INPUT}\n"));
    let output = json_output(&input);
    assert_status(&output, 0);
    assert!(output.stderr.is_empty());
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(report["summary"].get("longest_input_gap_ms").is_none());
    assert!(report["events"][0].get("input_gap_ms").is_none());
}

#[test]
fn invalid_input_and_usage_produce_no_artifact() {
    let scratch = Scratch::new();
    let destination = scratch.0.join("report.json");
    let unrecognized = scratch.input("SIM unrelated file\n");
    let output = inspect()
        .arg(&unrecognized)
        .arg("--json")
        .arg("--output")
        .arg(&destination)
        .output()
        .unwrap();
    assert_error(&output, 1, "no captured HEX USB HID events");
    assert!(!destination.exists());

    for args in [
        &[][..],
        &[FIXTURE, "--json", "--json"],
        &[FIXTURE, "--output"],
        &[FIXTURE, "--unsupported"],
        &[FIXTURE, "another.txt"],
    ] {
        let output = inspect().args(args).output().unwrap();
        assert_error(&output, 2, "Usage: axlescribe inspect-hex-trace");
    }
}
