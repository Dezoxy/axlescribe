//! CLI output for the fixed, in-process engine benchmark.

use std::{
    io::{self, Write},
    process::ExitCode,
};

use axlescribe::{report::Source, scan::benchmark_simulated_engine, vbus::VirtualCan};

use crate::file_cli;

#[derive(serde::Serialize)]
struct BenchmarkReport {
    schema_version: u8,
    source: Source,
    address: &'static str,
    attempts: usize,
    successes: usize,
    failures: usize,
    elapsed_ms: u128,
    complete: bool,
}

pub(crate) async fn run(
    tester: VirtualCan,
    json: bool,
    output: &mut impl Write,
) -> io::Result<ExitCode> {
    let result = benchmark_simulated_engine(tester).await;
    let failures = result.attempts - result.successes;
    let report = BenchmarkReport {
        schema_version: 1,
        source: Source::Simulation,
        address: result.address,
        attempts: result.attempts,
        successes: result.successes,
        failures,
        elapsed_ms: result.elapsed.as_millis(),
        complete: failures == 0,
    };
    if json {
        file_cli::write_json(output, &report)?;
    } else {
        writeln!(
            output,
            "SIMULATED CAR: benchmark of the in-process virtual bus.\n\nEngine benchmark (address {})\nAttempts: {}\nSuccesses: {}\nFailures: {}\nElapsed: {} ms",
            report.address, report.attempts, report.successes, report.failures, report.elapsed_ms,
        )?;
    }
    Ok(if report.complete {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

#[cfg(test)]
mod tests {
    use axlescribe::{sim, vbus};

    use super::*;

    #[tokio::test]
    async fn benchmark_partial_reads_count_as_failures_and_report_incomplete() {
        let mut car = sim::demo_car();
        let engine = car
            .iter_mut()
            .find(|module| module.request_id == 0x7E0)
            .unwrap();
        engine.faults_need_extended_session = true;
        let (tester, car_end) = vbus::pair();
        let _car = sim::SimCar::start(car_end, car).unwrap();

        let mut output = Vec::new();
        assert_eq!(
            run(tester, true, &mut output).await.unwrap(),
            ExitCode::FAILURE
        );
        let report: serde_json::Value = serde_json::from_slice(&output).unwrap();
        assert_eq!(report["attempts"], 10);
        assert_eq!(report["successes"], 0);
        assert_eq!(report["failures"], 10);
        assert_eq!(report["complete"], false);
    }
}
