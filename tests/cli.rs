//! The command line: flags, which stream each message goes to, exit status.
//!
//! These run the built binary, so they cover `src/main.rs`, which the other
//! tests do not reach. Exit status 1 (a scan not to rely on) needs a car that
//! misbehaves, which the command line cannot ask for; `tests/misbehaving.rs`
//! covers the report that status is decided from.

use std::process::{Command, Output};

fn axlescribe(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_axlescribe"))
        .args(args)
        .output()
        .expect("the binary runs")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

const AIRBAG_FAULTS_UNREAD: &str = "faults       not read";

#[test]
fn a_simulated_scan_says_so_first_and_exits_0() {
    let output = axlescribe(&["--sim"]);

    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let report = stdout(&output);
    assert!(
        report.starts_with("SIMULATED CAR: every value below is invented.\n"),
        "{report}"
    );
    assert!(report.contains("19 CAN gateway (0x710)"), "{report}");
    // The demo airbag module refuses its fault list in the default session.
    assert!(report.contains(AIRBAG_FAULTS_UNREAD), "{report}");
    assert_eq!(stderr(&output), "");
}

#[test]
fn the_extended_session_flag_reads_the_list_the_default_scan_cannot() {
    let output = axlescribe(&["--sim", "--extended-session"]);

    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let report = stdout(&output);
    assert!(
        report.contains("session      extended (requested by this scan)"),
        "{report}"
    );
    assert!(!report.contains(AIRBAG_FAULTS_UNREAD), "{report}");
}

#[test]
fn help_goes_to_stdout_and_exits_0() {
    for flag in ["-h", "--help"] {
        let output = axlescribe(&[flag]);

        assert_eq!(output.status.code(), Some(0), "{flag}");
        assert!(
            stdout(&output).contains("Usage: axlescribe --sim"),
            "{flag}: {}",
            stdout(&output)
        );
        assert_eq!(stderr(&output), "", "{flag}");
    }
}

#[test]
fn an_unknown_argument_is_named_and_exits_2_before_any_scan() {
    // Also after --sim: the arguments are checked before anything runs.
    for args in [&["--bogus"][..], &["--sim", "--bogus"]] {
        let output = axlescribe(args);

        assert_eq!(output.status.code(), Some(2), "{args:?}");
        let message = stderr(&output);
        assert!(
            message.starts_with("axlescribe: unknown argument '--bogus'"),
            "{args:?}: {message}"
        );
        assert!(message.contains("Usage: axlescribe --sim"), "{message}");
        assert_eq!(stdout(&output), "", "{args:?}: no scan output");
    }
}

#[test]
fn without_sim_it_refuses_and_exits_2_since_no_adapter_is_supported() {
    let output = axlescribe(&[]);

    assert_eq!(output.status.code(), Some(2));
    let message = stderr(&output);
    assert!(
        message.starts_with("axlescribe: no hardware adapter is supported yet; run with --sim"),
        "{message}"
    );
    assert_eq!(stdout(&output), "", "no scan output");
}
