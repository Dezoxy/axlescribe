use serde_json::{Value, json};
use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

const FIXTURE: &str = "tests/fixtures/sim-measurement-log.csv";
const LOG: &str = include_str!("fixtures/sim-measurement-log.csv");

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        loop {
            let path = std::env::temp_dir().join(format!(
                "axlescribe-replay-log-{}-{}",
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
        let path = self.0.join("saved measurements.csv");
        fs::write(&path, bytes).unwrap();
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn replay(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_axlescribe"))
        .arg("replay-log")
        .args(args)
        .output()
        .unwrap()
}

fn assert_result(output: &Output, code: i32) {
    assert_eq!(
        output.status.code(),
        Some(code),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
}

fn assert_error(output: &Output, code: i32) {
    assert_eq!(
        output.status.code(),
        Some(code),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stdout.is_empty());
    assert!(!output.stderr.is_empty());
}

fn row_containing(needle: &str) -> usize {
    LOG.lines().position(|line| line.contains(needle)).unwrap() + 1
}

#[test]
fn keeps_section_resets_and_replays_each_signal_in_stable_time_order() {
    let output = replay(&[FIXTURE, "--json"]);
    assert_result(&output, 0);
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["schema_version"], 1);
    assert_eq!(report["source"], "vcds_measurement_log");
    assert_eq!(report["complete"], true);
    assert_eq!(report["warnings"], json!([]));

    let sections = report["sections"].as_array().unwrap();
    assert_eq!(sections.len(), 2);

    let first = &sections[0];
    assert_eq!(
        first["signals"],
        json!([
            {"id": "IDE00001", "name": "SIM Temperature", "unit": "°C"},
            {"id": "IDE00002-ENG000001", "name": "SIM State", "unit": null}
        ])
    );
    assert_eq!(first["untimed"], json!([]));
    let row_a = row_containing("12.50");
    let row_b = row_containing("13.75");
    let row_c = row_containing("14.00");
    assert_eq!(
        first["readings"],
        json!([
            {"signal": 2, "time": "0.10", "value": "SIM Idle", "row": row_a},
            {"signal": 1, "time": "0.20", "value": "12.50", "row": row_a},
            {"signal": 2, "time": "0.200", "value": "SIM Ready", "row": row_b},
            {"signal": 1, "time": "0.30", "value": "13.75", "row": row_b},
            {"signal": 1, "time": "0.40", "value": "14.00", "row": row_c},
            {"signal": 2, "time": "0.40", "value": null, "row": row_c}
        ])
    );
    assert_eq!(
        first["markers"],
        json!([{"row": row_b, "value": "SIM Mark, one"}])
    );
    assert_eq!(sections[1]["readings"][0]["time"], "0.00");
    assert_eq!(sections[1]["readings"][0]["value"], "15.00");
    assert_eq!(sections[1]["markers"], json!([]));
}

#[test]
fn text_replays_windows_1252_names_values_and_units() {
    let scratch = Scratch::new();
    let mut legacy = LOG
        .replace('°', "~")
        .replace("SIM Idle", "SIM [Idle]")
        .replace("SIM Mark, one", "SIM Mark, one\nSIM second\tline")
        .replace('\n', "\r\n")
        .into_bytes();
    for byte in &mut legacy {
        *byte = match *byte {
            b'~' => 0xb0,
            b'[' => 0x93,
            b']' => 0x94,
            other => other,
        };
    }
    let input = scratch.input(&legacy);
    let output = replay(&[input.to_str().unwrap()]);
    assert_result(&output, 0);
    let text = std::str::from_utf8(&output.stdout).unwrap();
    for expected in ["SIM Temperature", "°C", "SIM “Idle”", "SIM Mark, one"] {
        assert!(text.contains(expected), "{text}");
    }
    assert!(
        text.contains(r"SIM Mark, one\r\nSIM second\tline"),
        "{text}"
    );
    let destination = scratch.0.join("saved report.txt");
    let saved = replay(&[
        input.to_str().unwrap(),
        "--output",
        destination.to_str().unwrap(),
    ]);
    assert_result(&saved, 0);
    assert!(saved.stdout.is_empty());
    assert_eq!(fs::read(destination).unwrap(), output.stdout);

    let output = replay(&[input.to_str().unwrap(), "--json"]);
    assert_result(&output, 0);
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let reading = &report["sections"][0]["readings"][0];
    assert_eq!(reading["row"], row_containing("12.50"));
    assert_eq!(reading["value"], "SIM “Idle”");
}

#[test]
fn recovers_untimed_pairs_and_saves_the_partial_report_without_clobbering() {
    let scratch = Scratch::new();
    let partial = LOG
        .replace("0.20,12.50", ",12.50")
        .replace("0.200,SIM Ready", "SIM-bad-time,SIM Ready");
    assert_ne!(partial, LOG);
    let input = scratch.input(partial.as_bytes());
    let path = input.to_str().unwrap();
    let output = replay(&[path, "--json"]);
    assert_result(&output, 1);
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["complete"], false);
    let section = &report["sections"][0];
    let row_a = row_containing("12.50");
    let row_b = row_containing("13.75");
    let warnings = report["warnings"].as_array().unwrap();
    for (row, reason) in [(row_a, "missing timestamp"), (row_b, "invalid timestamp")] {
        assert!(warnings.iter().any(|warning| {
            let warning = warning.as_str().unwrap();
            warning.contains(&format!("line {row}:")) && warning.contains(reason)
        }));
    }
    assert_eq!(section["untimed"][0]["row"], row_a);
    assert_eq!(section["untimed"][0]["signal"], 1);
    assert_eq!(section["untimed"][0]["time"], Value::Null);
    assert_eq!(section["untimed"][0]["value"], "12.50");
    assert_eq!(
        section["untimed"][1],
        json!({"signal": 2, "row": row_b, "time": "SIM-bad-time", "value": "SIM Ready"})
    );
    assert_eq!(section["untimed"].as_array().unwrap().len(), 2);
    assert_eq!(section["readings"][0]["value"], "SIM Idle");
    assert_eq!(section["readings"][1]["value"], "13.75");
    assert_eq!(section["markers"][0]["value"], "SIM Mark, one");
    assert_eq!(report["sections"][1]["readings"][0]["value"], "15.00");

    let destination = scratch.0.join("saved report.json");
    let save_args = [path, "--json", "--output", destination.to_str().unwrap()];
    let saved = replay(&save_args);
    assert_result(&saved, 1);
    assert!(saved.stdout.is_empty());
    assert_eq!(fs::read(&destination).unwrap(), output.stdout);

    assert_error(&replay(&save_args), 1);
    assert_eq!(fs::read(&destination).unwrap(), output.stdout);
    assert_eq!(fs::read(input).unwrap(), partial.as_bytes());
}

#[test]
fn short_rows_keep_the_pairs_actually_printed() {
    let scratch = Scratch::new();
    let partial = LOG.replace("0.20,12.50,0.10,SIM Idle,,,,", "0.20,12.50");
    let input = scratch.input(partial.as_bytes());
    let output = replay(&[input.to_str().unwrap(), "--json"]);
    assert_result(&output, 1);
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let section = &report["sections"][0];
    assert_eq!(section["untimed"], json!([]));
    assert_eq!(section["readings"][0]["value"], "12.50");
    assert_eq!(report["sections"][1]["readings"][0]["value"], "15.00");
}

#[test]
fn ordinary_data_can_contain_header_like_text() {
    let scratch = Scratch::new();
    let input = scratch.input(
        concat!(
            "Marker,TIME,Loc. IDE00001,TIME,Loc. IDE00002,TIME,Loc. IDE00003\n",
            ",STAMP,SIM A,STAMP,SIM B,STAMP,SIM C\n",
            ",,,,,,\n",
            "Marker,0.10,TIME,0.20,SIM Ready,VCDS Version: SIM bad time,SIM Text\n",
            ",0.30,Loc. SIM value,0.40,SIM Off,0.50,SIM On\n",
            "Sunday,1,SIM A,2,SIM 12:45,3,SIM C\n",
        )
        .as_bytes(),
    );
    let output = replay(&[input.to_str().unwrap(), "--json"]);
    assert_result(&output, 1);
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let section = &report["sections"][0];
    assert_eq!(section["readings"].as_array().unwrap().len(), 8);
    assert_eq!(section["readings"][0]["value"], "TIME");
    assert_eq!(section["readings"][2]["value"], "Loc. SIM value");
    assert_eq!(
        section["markers"],
        json!([{"row": 4, "value": "Marker"}, {"row": 6, "value": "Sunday"}])
    );
    assert_eq!(
        section["untimed"],
        json!([{
            "signal": 3, "row": 4, "time": "VCDS Version: SIM bad time", "value": "SIM Text"
        }])
    );
}

#[test]
fn malformed_repeated_header_does_not_apply_the_preceding_labels() {
    let scratch = Scratch::new();
    let (first, second) = LOG.split_once("\n\n").unwrap();
    let malformed = second
        .replace(
            "STAMP,SIM Temperature",
            "SIM Bad Stamp,SIM Other Temperature",
        )
        .replace("15.00", "99.99");
    let partial = format!("{first}\n\n{malformed}\n{second}");
    let input = scratch.input(partial.as_bytes());
    let output = replay(&[input.to_str().unwrap(), "--json"]);
    assert_result(&output, 1);
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let sections = report["sections"].as_array().unwrap();
    assert_eq!(sections.len(), 2);
    assert_eq!(sections[0]["readings"].as_array().unwrap().len(), 6);
    assert_eq!(sections[1]["readings"].as_array().unwrap().len(), 2);
    assert_eq!(sections[1]["readings"][0]["value"], "15.00");
}

#[test]
fn leaves_no_report_on_input_or_usage_errors() {
    let scratch = Scratch::new();
    let input = scratch.input(b"Marker,TIME,Speed\n,0.12,3\n");
    let destination = scratch.0.join("result.json");
    let output = destination.to_str().unwrap();
    for (args, code) in [
        (
            vec![input.to_str().unwrap(), "--json", "--output", output],
            1,
        ),
        (
            vec!["tests/fixtures/missing-sim-log.csv", "--output", output],
            1,
        ),
        (vec!["--output", output], 2),
        (vec![FIXTURE, "--output"], 2),
        (vec![FIXTURE, "--unknown"], 2),
    ] {
        assert_error(&replay(&args), code);
        assert!(!destination.exists());
    }
}
