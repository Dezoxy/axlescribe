use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
};

use axlescribe::{
    clear_run::{Action, Run},
    sim_clear::ClearSession,
};
use serde_json::{Value, json};

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        loop {
            let path = std::env::temp_dir().join(format!(
                "axlescribe-clear-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("{}: {e}", path.display()),
            }
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_axlescribe"))
}

fn clear(path: &Path, selection: &str) -> Command {
    let mut cmd = cli();
    cmd.args(["--sim", "--clear-selected", selection, "--run-dir"])
        .arg(path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    cmd
}

fn confirmed(path: &Path, selection: &str, answer: &[u8]) -> Output {
    let mut child = clear(path, selection).spawn().unwrap();
    child.stdin.take().unwrap().write_all(answer).unwrap();
    child.wait_with_output().unwrap()
}

fn inspect(path: &Path, code: i32) -> Value {
    let out = cli()
        .arg("inspect-clear-run")
        .arg(path)
        .arg("--json")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(code), "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
    serde_json::from_slice(&out.stdout).unwrap()
}

#[test]
fn confirmed_order_is_saved_and_recovery_only_reads() {
    let scratch = Scratch::new();
    let dir = scratch.0.join("new run");
    let result = confirmed(&dir, "09,01", b"SIM 09 01\n");
    assert_eq!(result.status.code(), Some(0), "{result:?}");
    assert!(String::from_utf8_lossy(&result.stderr).contains("SIM 09 01"));
    assert!(!result.stdout.is_empty());
    let saved = fs::read(dir.join("journal.jsonl")).unwrap();
    let before = fs::read(dir.join("pre-clear.json")).unwrap();
    let report = inspect(&dir, 0);
    assert_eq!(report["schema_version"], 1);
    assert_eq!(report["selection"], json!(["09", "01"]));
    assert_eq!(report["source"], "simulation");
    assert_eq!(report["complete"], true);
    for m in report["modules"].as_array().unwrap() {
        assert_eq!(m["action"], "confirmed");
        assert_eq!(m["verification"], "empty");
        assert_eq!(m["readback"]["faults"], json!([]));
    }
    assert_eq!(report["before"][0]["faults"].as_array().unwrap().len(), 1);
    assert_eq!(report["before"][1]["faults"].as_array().unwrap().len(), 2);
    // A previous run directory cannot serve as confirmation for a later run.
    assert_eq!(
        clear(&dir, "09,01").output().unwrap().status.code(),
        Some(1)
    );
    assert_eq!(fs::read(dir.join("pre-clear.json")).unwrap(), before);
    assert_eq!(fs::read(dir.join("journal.jsonl")).unwrap(), saved);
}

#[test]
fn invalid_scopes_and_declined_confirmation_never_attempt_a_module() {
    let scratch = Scratch::new();
    let dir = scratch.0.join("run");
    for invalid in ["", "01,01", "09,15", "01,", "all"] {
        assert_eq!(
            clear(&dir, invalid).output().unwrap().status.code(),
            Some(2)
        );
        assert!(!dir.exists());
    }
    for flags in [
        &["--json"][..],
        &["--extended-session"],
        &["--module", "01"],
        &["--benchmark"],
    ] {
        assert_eq!(
            clear(&dir, "01")
                .args(flags)
                .output()
                .unwrap()
                .status
                .code(),
            Some(2)
        );
        assert!(!dir.exists());
    }
    let out = confirmed(&dir, "01,09", b"SIM 09 01\n");
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let report = inspect(&dir, 1);
    assert!(
        report["modules"]
            .as_array()
            .unwrap()
            .iter()
            .all(|m| m["action"] == "not_attempted")
    );
}

#[test]
fn killing_the_cli_at_the_confirmation_prompt_preserves_the_snapshot() {
    let scratch = Scratch::new();
    let dir = scratch.0.join("run");
    let mut child = clear(&dir, "01").spawn().unwrap();
    let mut err = BufReader::new(child.stderr.take().unwrap());
    let mut line = String::new();
    loop {
        line.clear();
        assert_ne!(
            err.read_line(&mut line).unwrap(),
            0,
            "no confirmation prompt"
        );
        if line.contains("Type SIM 01") {
            break;
        }
    }
    assert!(dir.join("pre-clear.json").is_file());
    child.kill().unwrap();
    child.wait().unwrap();
    let report = inspect(&dir, 1);
    assert_eq!(report["modules"][0]["action"], "not_attempted");
}

// Run this test in a child test process so the parent can kill the actual
// journal writer at a synchronized boundary without hooks in the production CLI.
#[tokio::test]
async fn journal_writer_child() {
    let Some(dir) = std::env::var_os("AXLESCRIBE_TEST_KILL_RUN_DIR") else {
        return;
    };
    let car = ClearSession::start().unwrap();
    let before = car.read("01").await.unwrap();
    let other = car.read("09").await.unwrap();
    let mut run = Run::create(Path::new(&dir), &[before.clone(), other]).unwrap();
    let phase = std::env::var("AXLESCRIBE_TEST_KILL_PHASE").unwrap();
    run.intent("01").unwrap();
    if phase == "outcome" || phase == "verified" {
        car.apply(&before).unwrap();
        run.action("01", Action::Confirmed).unwrap();
    }
    if phase == "verified" {
        let readback = car.read("01").await.unwrap();
        run.verification("01", Some(&readback)).unwrap();
    }
    let mut out = std::io::stdout().lock();
    writeln!(out, "JOURNAL SYNCED").unwrap();
    out.flush().unwrap();
    drop(out);
    let mut byte = [0];
    std::io::stdin().read_exact(&mut byte).unwrap();
}

#[test]
fn recovery_after_writer_death_never_infers_an_action_from_intent() {
    let scratch = Scratch::new();
    for (phase, action, verification) in [
        ("intent", "uncertain", "unknown"),
        ("outcome", "confirmed", "unknown"),
        ("verified", "confirmed", "empty"),
    ] {
        let dir = scratch.0.join(phase);
        let mut writer = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "journal_writer_child", "--nocapture"])
            .env("AXLESCRIBE_TEST_KILL_PHASE", phase)
            .env("AXLESCRIBE_TEST_KILL_RUN_DIR", &dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut reader = BufReader::new(writer.stdout.take().unwrap());
        let mut line = String::new();
        loop {
            line.clear();
            assert_ne!(
                reader.read_line(&mut line).unwrap(),
                0,
                "child exited before {phase}"
            );
            if line.contains("JOURNAL SYNCED") {
                break;
            }
        }
        writer.kill().unwrap();
        writer.wait().unwrap();
        let bytes = fs::read(dir.join("journal.jsonl")).unwrap();
        let report = inspect(&dir, 1);
        assert_eq!(report["modules"][0]["action"], action);
        assert_eq!(report["modules"][0]["verification"], verification);
        assert_eq!(report["modules"][1]["action"], "not_attempted");
        assert_eq!(fs::read(dir.join("journal.jsonl")).unwrap(), bytes);
    }
}
