use std::process::{Command, Output};

use serde_json::Value;

fn axlescribe(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_axlescribe"))
        .args(args)
        .output()
        .expect("the binary runs")
}

fn assert_exit(output: &Output, code: i32) {
    assert_eq!(
        output.status.code(),
        Some(code),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn rejects_benchmark_without_simulation_or_with_other_modes() {
    for args in [
        &["--benchmark"][..],
        &["--sim", "--benchmark", "--benchmark"],
        &["--sim", "--benchmark", "--list-modules"],
        &["--sim", "--module", "01", "--benchmark"],
        &["--sim", "--benchmark", "--extended-session"],
        &["--sim", "--benchmark", "--supported-codes"],
        &["--sim", "--benchmark", "--iterations", "20"],
    ] {
        let output = axlescribe(args);
        assert_exit(&output, 2);
        assert!(output.stdout.is_empty(), "{args:?}");
        assert!(!output.stderr.is_empty(), "{args:?}");
    }
}

#[test]
fn rejects_recording_in_either_flag_order_without_creating_a_file() {
    let path =
        std::env::temp_dir().join(format!("axlescribe-benchmark-{}.csv", std::process::id()));
    assert!(!path.exists());
    let destination = path.to_str().unwrap();
    for args in [
        ["--sim", "--benchmark", "--record-log", destination],
        ["--sim", "--record-log", destination, "--benchmark"],
    ] {
        let output = axlescribe(&args);
        assert_exit(&output, 2);
        assert!(output.stdout.is_empty());
        assert!(!output.stderr.is_empty());
        assert!(!path.exists());
    }
}

#[test]
fn text_and_json_report_ten_simulated_engine_reads() {
    let output = axlescribe(&["--sim", "--benchmark"]);
    assert_exit(&output, 0);
    assert!(output.stderr.is_empty());
    let text = std::str::from_utf8(&output.stdout).unwrap();
    assert!(text.starts_with("SIMULATED CAR:"));
    for expected in [
        "Engine benchmark (address 01)",
        "Attempts: 10",
        "Successes: 10",
        "Failures: 0",
    ] {
        assert!(text.lines().any(|line| line == expected), "{text}");
    }
    let elapsed = text
        .lines()
        .find_map(|line| line.strip_prefix("Elapsed: "))
        .and_then(|value| value.strip_suffix(" ms"))
        .and_then(|value| value.parse::<f64>().ok())
        .expect("an elapsed duration in milliseconds");
    assert!(elapsed.is_finite() && elapsed >= 0.0);

    let output = axlescribe(&["--sim", "--benchmark", "--json"]);
    assert_exit(&output, 0);
    assert!(output.stderr.is_empty());
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["schema_version"], 1);
    assert_eq!(report["source"], "simulation");
    assert_eq!(report["address"], "01");
    assert_eq!(report["attempts"], 10);
    assert_eq!(report["successes"], 10);
    assert_eq!(report["failures"], 0);
    assert_eq!(report["complete"], true);
    let elapsed = report["elapsed_ms"].as_f64().unwrap();
    assert!(elapsed.is_finite() && elapsed >= 0.0);
}
