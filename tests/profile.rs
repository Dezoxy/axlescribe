use serde_json::{Value, json};
use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

const FIXTURE: &str = "tests/fixtures/sim-scan-profiles.txt";
const PROFILES: &str = include_str!("fixtures/sim-scan-profiles.txt");

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        loop {
            let path = std::env::temp_dir().join(format!(
                "axlescribe-profile-{}-{}",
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

    fn input(&self, name: &str, data: impl AsRef<[u8]>) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, data).unwrap();
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn command() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_axlescribe"));
    command.arg("inspect-profile");
    command
}

fn inspect(args: &[&str]) -> Output {
    command().args(args).output().unwrap()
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

fn report(output: &Output, code: i32) -> Value {
    assert_result(output, code);
    let parsed: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(parsed["schema_version"], 1);
    assert_eq!(parsed["source"], "vcds_scan_profiles");
    parsed
}

#[test]
fn finds_case_insensitive_matches_and_preserves_source_fields() {
    let parsed = report(&inspect(&[FIXTURE, "8u", "--json"]), 0);
    assert_eq!(parsed["selector"], "8U");
    assert_eq!(parsed["outcome"], "found");
    assert_eq!(parsed["complete"], true);
    assert_eq!(parsed["warnings"], json!([]));
    assert_eq!(
        parsed["matches"],
        json!([
            {"line": 3, "code": "8U", "description": "SIM Mixed", "entries": ["00", "01", "0a"]},
            {"line": 5, "code": "8u", "description": "SIM Duplicate", "entries": ["19", "00", "0B", "19"]}
        ])
    );

    let lone_zero = report(&inspect(&[FIXTURE, "s2", "--json"]), 0);
    assert_eq!(
        lone_zero["matches"],
        json!([{"line": 6, "code": "S2", "description": "SIM Lone zero", "entries": ["00"]}])
    );
    let text = inspect(&[FIXTURE, "s2"]);
    assert_result(&text, 0);
    let text = String::from_utf8(text.stdout).unwrap();
    assert!(text.contains("SIM Lone zero"), "{text}");
    assert!(text.contains("Profile entries: 00"), "{text}");
}

#[test]
fn reports_missing_profiles_in_usable_catalogs_and_rejects_unrelated_input() {
    let scratch = Scratch::new();
    let empty = scratch.input("empty.txt", "");
    let comments = scratch.input("comments.txt", b" ; SIM comment\r\n\r\n; SIM next\r\n");
    for path in [FIXTURE, empty.to_str().unwrap(), comments.to_str().unwrap()] {
        let parsed = report(&inspect(&[path, "s9", "--json"]), 1);
        assert_eq!(parsed["selector"], "S9");
        assert_eq!(parsed["outcome"], "not_found");
        assert_eq!(parsed["complete"], true);
        assert_eq!(parsed["matches"], json!([]));
        assert_eq!(parsed["warnings"], json!([]));
    }

    let unrelated = scratch.input("unrelated.txt", "SIM unrelated input\n");
    let destination = scratch.0.join("result.json");
    assert_error(
        &inspect(&[
            unrelated.to_str().unwrap(),
            "S9",
            "--json",
            "--output",
            destination.to_str().unwrap(),
        ]),
        1,
    );
    assert!(!destination.exists());
}

#[test]
fn preserves_valid_rows_in_partial_catalogs_and_refuses_to_replace_saved_reports() {
    let scratch = Scratch::new();
    let partial = PROFILES.replace("  ; SIM source order matters", "8U,SIM Invalid entry,01,ZZ");
    let input = scratch.input("partial catalog.txt", partial);
    let path = input.to_str().unwrap();
    let output = inspect(&[path, "8u", "--json"]);
    let parsed = report(&output, 1);
    assert_eq!(parsed["outcome"], "found");
    assert_eq!(parsed["complete"], false);
    assert_eq!(parsed["matches"].as_array().unwrap().len(), 2);
    assert_eq!(parsed["matches"][0]["line"], 3);
    assert_eq!(parsed["matches"][1]["line"], 5);
    assert!(
        parsed["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| { item.as_str().unwrap().contains("line 4") })
    );
    let missing = report(&inspect(&[path, "s9", "--json"]), 1);
    assert_eq!(missing["complete"], false);
    assert_eq!(missing["outcome"], "not_found");
    assert_eq!(missing["warnings"], parsed["warnings"]);

    let destination = scratch.0.join("result.json");
    let save_args = [
        path,
        "8u",
        "--json",
        "--output",
        destination.to_str().unwrap(),
    ];
    let saved = inspect(&save_args);
    assert_result(&saved, 1);
    assert!(saved.stdout.is_empty());
    assert_eq!(fs::read(&destination).unwrap(), output.stdout);
    assert_error(&inspect(&save_args), 1);
    assert_eq!(fs::read(&destination).unwrap(), output.stdout);
}

#[test]
fn enforces_operand_syntax_and_allows_dash_prefixed_filenames_after_separator() {
    for args in [
        &[][..],
        &[FIXTURE],
        &[FIXTURE, "8U", "extra"],
        &[FIXTURE, "s-1"],
        &[FIXTURE, " "],
        &[FIXTURE, "8U", "--output"],
    ] {
        assert_error(&inspect(args), 2);
    }

    let scratch = Scratch::new();
    scratch.input("-profile.txt", PROFILES);
    let output = command()
        .current_dir(&scratch.0)
        .args(["--json", "--", "-profile.txt", "8u"])
        .output()
        .unwrap();
    assert_eq!(report(&output, 0)["outcome"], "found");
}
