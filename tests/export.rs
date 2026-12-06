use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
};

const COMPLETE: &str = "tests/fixtures/sim-autoscan.txt";
const PARTIAL: &str = "tests/fixtures/inspect-partial.txt";
const INTERRUPTED: &str = "tests/fixtures/sim-interrupted.txt";
const FOLLOWUP: &str = "tests/fixtures/sim-followup.txt";
const IDENTIFICATION: &str = "tests/fixtures/saved-identification.txt";

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        loop {
            let path = std::env::temp_dir().join(format!(
                "axlescribe-export-{}-{}",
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

    fn destination(&self) -> PathBuf {
        self.0.join("saved report")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn command(args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_axlescribe"));
    command.args(args);
    command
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

fn export(args: &[&str], path: &Path) -> Output {
    command(args).arg("--output").arg(path).output().unwrap()
}

fn assert_export(args: &[&str], code: i32) -> Vec<u8> {
    let stdout = command(args).output().unwrap();
    assert_result(&stdout, code);
    assert!(!stdout.stdout.is_empty());

    let scratch = Scratch::new();
    let destination = scratch.destination();
    let saved = export(args, &destination);
    assert_result(&saved, code);
    assert!(saved.stdout.is_empty());

    let bytes = fs::read(destination).unwrap();
    assert_eq!(bytes, stdout.stdout, "{args:?}");
    assert_eq!(fs::read_dir(&scratch.0).unwrap().count(), 1);
    bytes
}

#[test]
fn files_match_stdout_in_both_formats_for_complete_and_exit_one_results() {
    for (args, code) in [
        (&["import", COMPLETE][..], 0),
        (&["inspect", COMPLETE], 0),
        (&["inspect", IDENTIFICATION, "01"], 0),
        (&["compare", COMPLETE, FOLLOWUP], 0),
        (&["import", PARTIAL], 1),
        (&["inspect", PARTIAL, "000b"], 1),
        (&["inspect", COMPLETE, "0b"], 1),
        (&["compare", COMPLETE, INTERRUPTED], 1),
    ] {
        assert_export(args, code);
        let mut args = args.to_vec();
        args.push("--json");
        let saved: Value = serde_json::from_slice(&assert_export(&args, code)).unwrap();
        assert_eq!(saved["schema_version"], 1, "{args:?}");
    }
}

#[test]
fn interrupted_and_partial_exports_preserve_the_available_evidence() {
    for (args, expected) in [
        (
            &["import", INTERRUPTED][..],
            &["Gateway discovery failed"][..],
        ),
        (&["inspect", INTERRUPTED], &["Gateway discovery failed"]),
        (
            &["inspect", PARTIAL, "000a"],
            &["000A", "SIM Long", "Missing end of scan"],
        ),
    ] {
        let bytes = assert_export(args, 1);
        let text = String::from_utf8(bytes).unwrap();
        for item in ["Source: VCDS Auto-Scan (saved file)", "Report: incomplete"]
            .into_iter()
            .chain(expected.iter().copied())
        {
            assert!(text.contains(item), "{args:?}: {text}");
        }

        let mut args = args.to_vec();
        args.push("--json");
        let saved: Value = serde_json::from_slice(&assert_export(&args, 1)).unwrap();
        assert_eq!(saved["source"], "vcds_auto_scan");
        assert_eq!(saved["complete"], false);
        if args.contains(&INTERRUPTED) {
            assert_eq!(saved["controllers"], json!([]));
            assert!(
                saved["warnings"]
                    .as_array()
                    .unwrap()
                    .contains(&json!("Gateway discovery failed"))
            );
        } else {
            assert_eq!(saved["controller"]["address"], "000A");
            assert_eq!(saved["controller"]["name"], "SIM Long");
            assert_eq!(saved["controller"]["read"], "responded");
        }
    }
}

#[test]
fn successive_scan_exports_keep_changed_status_and_unknown_later_faults() {
    // The later report only lists steering in the gateway summary.
    let args = ["compare", FOLLOWUP, COMPLETE];
    let text = String::from_utf8(assert_export(&args, 0)).unwrap();
    for item in [
        "24567: still reported (status changed)",
        "03500: unknown after",
    ] {
        assert!(text.contains(item), "{text}");
    }

    let saved: Value = serde_json::from_slice(&assert_export(
        &["compare", FOLLOWUP, COMPLETE, "--json"],
        0,
    ))
    .unwrap();
    let changed = &saved["controllers"][0]["faults"]["codes"][1];
    assert_eq!(changed["code"], "24567");
    assert_eq!(changed["outcome"], "still_reported");
    assert_eq!(changed["status_changed"], true);
    assert_eq!(changed["before"][0]["status"], "010");
    assert_eq!(changed["after"][0]["status"], "101");
    let steering = &saved["controllers"][1];
    assert_eq!(steering["after"]["read"], "listed_only");
    assert_eq!(steering["faults"]["codes"][0]["code"], "03500");
    assert_eq!(steering["faults"]["codes"][0]["outcome"], "unknown_after");
}

#[test]
fn existing_files_including_input_aliases_are_never_overwritten() {
    let scratch = Scratch::new();
    let input = scratch.0.join("input.txt");
    let alias = scratch.0.join("alias.txt");
    let occupied = scratch.destination();
    let original = fs::read(COMPLETE).unwrap();
    fs::write(&input, &original).unwrap();
    fs::hard_link(&input, &alias).unwrap();
    fs::write(&occupied, b"existing output").unwrap();

    let args = ["import", input.to_str().unwrap()];
    for destination in [&input, &alias, &occupied, &scratch.0] {
        assert_error(&export(&args, destination), 1);
    }

    assert_eq!(fs::read(&input).unwrap(), original);
    assert_eq!(fs::read(&alias).unwrap(), original);
    assert_eq!(fs::read(&occupied).unwrap(), b"existing output");
    assert_eq!(fs::read_dir(&scratch.0).unwrap().count(), 3);
}

#[test]
fn competing_exports_publish_exactly_one_complete_report() {
    let scratch = Scratch::new();
    let destination = scratch.destination();
    let contenders = [
        (&["import"][..], &["import", COMPLETE][..]),
        (
            &["import", "--json"][..],
            &["import", "--json", COMPLETE][..],
        ),
    ];
    let children = contenders.map(|(options, _)| {
        command(options)
            .arg("--output")
            .arg(&destination)
            .args(["--", COMPLETE])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    });
    let results = children.map(|child| child.wait_with_output().unwrap());
    assert_ne!(
        results[0].status.success(),
        results[1].status.success(),
        "{results:?}"
    );
    let winner = usize::from(results[1].status.success());
    assert_result(&results[winner], 0);
    assert!(results[winner].stdout.is_empty());
    assert_error(&results[1 - winner], 1);
    let expected = command(contenders[winner].1).output().unwrap();
    assert_result(&expected, 0);
    assert_eq!(fs::read(&destination).unwrap(), expected.stdout);
    assert_eq!(fs::read_dir(&scratch.0).unwrap().count(), 1);
}

#[test]
fn input_usage_and_destination_errors_leave_no_report() {
    let scratch = Scratch::new();
    let destination = scratch.destination();
    for (args, code) in [
        (&["import", "Cargo.toml"][..], 1),
        (&["inspect", "missing-inspect-fixture.txt", "01"], 1),
        (&["compare", COMPLETE, "missing-compare-fixture.txt"], 1),
        (&["inspect", COMPLETE, "xyz"], 2),
        (&["import", COMPLETE, "--unknown"], 2),
        (&["compare", COMPLETE], 2),
    ] {
        assert_error(&export(args, &destination), code);
        assert!(!destination.exists(), "{args:?}");
    }

    let missing_parent = scratch.0.join("missing parent");
    assert_error(
        &export(&["import", COMPLETE], &missing_parent.join("report")),
        1,
    );
    assert!(!missing_parent.exists());

    let missing_value = command(&["import", COMPLETE, "--output"]).output().unwrap();
    assert_error(&missing_value, 2);
    let duplicate = command(&["import", COMPLETE, "--output"])
        .arg(&destination)
        .arg("--output")
        .arg(scratch.0.join("another report"))
        .output()
        .unwrap();
    assert_error(&duplicate, 2);
    assert_eq!(fs::read_dir(&scratch.0).unwrap().count(), 0);
}
