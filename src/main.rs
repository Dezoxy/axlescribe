mod file_cli;
#[cfg(test)]
mod sim_cli_tests;
mod workshop_config;

use std::io::{self, Write};
use std::process::ExitCode;

use automotive::can::CanAdapter;
use axlescribe::report::DiagnosticReport;
use axlescribe::scan::{ScanOptions, scan};
use axlescribe::sim::{self, SimCar};
use axlescribe::vbus;

const USAGE: &str = "\
AxleScribe: work with saved VCDS Auto-Scans and scan a simulated MQB car

Usage: axlescribe --sim [--extended-session] [--json]
       axlescribe import [--json] [--output <PATH>] <FILE>
       axlescribe inspect [--json] [--output <PATH>] <FILE> [<ADDRESS>]
       axlescribe compare [--json] [--output <PATH>] <BEFORE> <AFTER>
       axlescribe preview [--no-branding] <FILE> --output <NEW.html>

  --sim                Scan the built-in simulated car.
  import <FILE>        Read an English saved VCDS Auto-Scan locally.
  inspect <FILE>       List saved controllers or show details for one address
                       (two or four hexadecimal digits).
  compare              Compare an earlier and a later saved Auto-Scan.
  preview <FILE>       Save a printable workshop report as standalone HTML.
  --json               Emit versioned JSON including available identifiers.
  --output <PATH>      Save a file command result to a new file.
  --no-branding        Skip the local workshop configuration for a preview.
  --extended-session   Let the scan open the extended diagnostic session on a
                       module that refuses a read in the default one. Never on
                       a moving car.
  -h, --help           Show this help.

File commands: 0 complete (including differences), 1 partial, missing
requested controller, invalid input, configuration or output error, 2 invalid usage.
Simulation exit status: 0 when a module answered and none failed outright; 1 when
nothing answered or a module answered and then gave nothing usable; 2 for a
usage error. Exit 0 does not mean every field or fault list was read: look
for 'incomplete' and 'faults not read' in the report.
";

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if let Some(mode) = args
        .first()
        .and_then(|a| a.to_str())
        .filter(|a| matches!(*a, "import" | "inspect" | "compare" | "preview"))
    {
        return file_cli::run(mode, &args[1..]);
    }
    let mut json = false;
    let mut simulated = false;
    let mut options = ScanOptions::default();
    for argument in &args {
        match argument.to_string_lossy().as_ref() {
            "--json" => json = true,
            "--sim" => simulated = true,
            "--extended-session" => options.extended_session_fallback = true,
            "-h" | "--help" => {
                print!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("axlescribe: unknown argument '{other}'\n\n{USAGE}");
                return ExitCode::from(2);
            }
        }
    }
    if !simulated {
        eprintln!("axlescribe: no hardware adapter is supported yet; run with --sim\n\n{USAGE}");
        return ExitCode::from(2);
    }

    let (tester, car_end) = vbus::pair();
    let _car = match SimCar::start(car_end, sim::demo_car()) {
        Ok(car) => car,
        Err(error) => {
            eprintln!("axlescribe: could not start the simulated car: {error}");
            return ExitCode::FAILURE;
        }
    };

    match run_simulation(tester, &options, json, &mut io::stdout()).await {
        Ok(status) => status,
        Err(error) => {
            let format = if json { "JSON" } else { "text" };
            eprintln!("axlescribe: {format} output: {error}");
            ExitCode::FAILURE
        }
    }
}

async fn run_simulation(
    tester: impl CanAdapter + Send + 'static,
    options: &ScanOptions,
    json: bool,
    output: &mut impl Write,
) -> io::Result<ExitCode> {
    let report = scan(tester, options).await;
    if json {
        file_cli::write_json(output, &DiagnosticReport::from_simulation(&report))?;
    } else {
        write!(
            output,
            "SIMULATED CAR: every value below is invented.\n\n{report}"
        )?;
    }
    Ok(if report.is_unreliable() {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}
