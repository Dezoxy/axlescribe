mod clear_cli;
mod file_cli;
mod hex_usb;
mod sim_benchmark;
#[cfg(test)]
mod sim_cli_tests;
mod workshop_config;

use std::fmt::Display;
use std::io::{self, Write};
use std::process::ExitCode;

use automotive::can::CanAdapter;
use axlescribe::autoscan::normalize_address;
use axlescribe::report::{DiagnosticReport, Source};
use axlescribe::scan::{ScanOptions, list_modules, read_module, scan};
use axlescribe::sim::{self, SimCar};
use axlescribe::vbus;

const USAGE: &str = "\
AxleScribe: work with saved VCDS files and scan a simulated MQB car

Usage: axlescribe --sim [--extended-session] [--json]
       axlescribe --sim --benchmark [--json]
       axlescribe --sim --record-log <NEW.csv>
       axlescribe --sim --clear-selected <01,09> --run-dir <NEW_DIR>
       axlescribe inspect-clear-run <DIR> [--json] [--output <PATH>]
       axlescribe --sim --list-modules [--json]
       axlescribe --sim --module <ADDRESS> [--supported-codes] [--extended-session] [--json]
       axlescribe import [--json] [--output <PATH>] <FILE>
       axlescribe inspect [--json] [--output <PATH>] <FILE> [<ADDRESS>]
       axlescribe inspect-block-map [--json] [--output <PATH>] <FILE>
       axlescribe compare-block-maps [--json] [--output <PATH>] <BEFORE> <AFTER>
       axlescribe inspect-profile <FILE> <CODE> [--json] [--output <PATH>]
       axlescribe inspect-optical-report <FILE> [--json] [--output <PATH>]
       axlescribe inspect-hex-trace <FILE> [--json] [--output <PATH>]
       axlescribe probe-hex-usb
       axlescribe replay-log <FILE> [--json] [--output <PATH>]
       axlescribe compare [--json] [--output <PATH>] <BEFORE> <AFTER>
       axlescribe preview [--no-branding] <FILE> --output <NEW.html>

  --sim                Scan the built-in simulated car.
  --benchmark          Time ten guarded direct reads of simulated engine 01.
  --record-log <PATH>  Write a deterministic simulated measurement CSV for replay.
  --clear-selected     Review and confirm visible faults on SIM 01, 09, or both.
  --run-dir <DIR>      Save the pre-clear evidence and journal to a new directory.
  inspect-clear-run    Read the durable evidence from a simulated clearing run.
  --list-modules       Show the simulated gateway's installed module list.
  --module <ADDRESS>   Read one simulated module at a two- or four-digit
                       hexadecimal logical address.
  --supported-codes    Show the simulator's supported and currently reported
                       fault codes for the selected module.
  import <FILE>        Read an English saved VCDS Auto-Scan locally.
  inspect <FILE>       List saved controllers or show details for one address
                       (two or four hexadecimal digits).
  inspect-block-map    Read a saved classic VCDS measuring-block CSV map.
  compare-block-maps   Compare groups and fields in two saved classic maps.
  inspect-profile      Show matching entries from a local VCDS chassis profile file.
  inspect-optical-report  Read a saved Standard optical-bus diagnostic table.
  inspect-hex-trace    Show USB events and input gaps in a saved HEX-V2 Wine trace.
  probe-hex-usb        Read the standard USB device descriptor on macOS.
  replay-log <FILE>    Replay a saved VCDS measurement log in timestamp order.
  compare              Compare an earlier and a later saved Auto-Scan.
  preview <FILE>       Save a printable workshop report as standalone HTML.
  --json               Emit versioned JSON including available identifiers.
  --output <PATH>      Save a file command result to a new file.
  --no-branding        Skip the local workshop configuration for a preview.
  --extended-session   Let the scan open the extended diagnostic session on a
                       module that refuses a read in the default one. Never on
                       a moving car.
  -h, --help           Show this help.

Use an authorized diagnostic tool for protected functions: Login/Coding II,
Security Access, legacy PIN/SKC and SFD. AxleScribe cannot perform them.

File commands: 0 complete (including differences), 1 partial, missing
requested controller or profile, invalid input, configuration or output error,
2 invalid usage.
USB probe exit status: 0 descriptor read, 1 probe unavailable or failed,
2 invalid usage.
Simulation exit status: 0 when a module answered and none failed outright; 1 when
nothing answered or a module answered and then gave nothing usable; 2 for a
usage error. Exit 0 does not mean every field or fault list was read: look
for 'incomplete' and 'faults not read' in the report.
With --list-modules, exit 0 means the list was available and exit 1 means it was
unavailable. With --module, exit 0 means the read completed and exit 1 means
a partial or failed read, no response, or an unknown address. With
--supported-codes, exit 1 also means the supported-code inventory is unavailable.
With --record-log, exit 0 means the CSV was saved. An output error exits 1.
Clearing and run inspection exit 0 for a fully verified result, 1 for any
other outcome or I/O error, and 2 for invalid usage.
";

const SIMULATION_NOTICE: &str = "SIMULATED CAR: every value below is invented.";

enum SimSelection {
    Benchmark,
    ListModules,
    Module(String),
}

fn usage_error(message: &str) -> ExitCode {
    eprintln!("axlescribe: {message}\n\n{USAGE}");
    ExitCode::from(2)
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args
        .first()
        .is_some_and(|argument| argument == "probe-hex-usb")
    {
        if args.len() != 1 {
            return usage_error("probe-hex-usb takes no arguments");
        }
        return hex_usb::run();
    }
    if let Some(mode) = args.first().and_then(|a| a.to_str()).filter(|a| {
        matches!(
            *a,
            "import"
                | "inspect"
                | "inspect-block-map"
                | "compare-block-maps"
                | "inspect-profile"
                | "inspect-optical-report"
                | "inspect-hex-trace"
                | "inspect-clear-run"
                | "replay-log"
                | "compare"
                | "preview"
        )
    }) {
        return file_cli::run(mode, &args[1..]);
    }
    let mut json = false;
    let mut simulated = false;
    let mut recording = None;
    let mut clear_selected = None;
    let mut run_dir = None;
    let mut supported_codes = false;
    let mut options = ScanOptions::default();
    let mut selection = None;
    let mut args = args.iter();
    while let Some(argument) = args.next() {
        match argument.to_string_lossy().as_ref() {
            "--json" => json = true,
            "--sim" => simulated = true,
            "--clear-selected" if clear_selected.is_none() => {
                let Some(raw) = args.next().and_then(|value| value.to_str()) else {
                    return usage_error("--clear-selected requires an ordered address list");
                };
                match clear_cli::selection(raw) {
                    Ok(addresses) => clear_selected = Some(addresses),
                    Err(reason) => return usage_error(&reason),
                }
            }
            "--run-dir" if run_dir.is_none() => {
                let Some(path) = args
                    .next()
                    .filter(|p| !p.as_encoded_bytes().starts_with(b"-"))
                else {
                    return usage_error("--run-dir requires a new directory path");
                };
                run_dir = Some(std::path::Path::new(path));
            }
            "--record-log" => {
                if recording.is_some() {
                    return usage_error("use --record-log only once");
                }
                let Some(path) = args
                    .next()
                    .filter(|p| !p.as_encoded_bytes().starts_with(b"-"))
                else {
                    return usage_error("--record-log requires a new file path");
                };
                recording = Some(std::path::Path::new(path));
            }
            "--supported-codes" if supported_codes => {
                return usage_error("use --supported-codes only once");
            }
            "--supported-codes" => supported_codes = true,
            "--extended-session" => options.extended_session_fallback = true,
            "--benchmark" | "--list-modules" | "--module" => {
                if selection.is_some() {
                    return usage_error("choose one of --benchmark, --list-modules or --module");
                }
                selection = Some(if argument == "--benchmark" {
                    SimSelection::Benchmark
                } else if argument == "--list-modules" {
                    SimSelection::ListModules
                } else {
                    let Some(address) = args
                        .next()
                        .and_then(|value| value.to_str())
                        .and_then(normalize_address)
                    else {
                        return usage_error("--module requires two or four hexadecimal digits");
                    };
                    SimSelection::Module(address)
                });
            }
            "-h" | "--help" => {
                print!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            other => return usage_error(&format!("unknown argument '{other}'")),
        }
    }
    if supported_codes && (!simulated || !matches!(selection, Some(SimSelection::Module(_)))) {
        return usage_error("--supported-codes requires --sim and --module");
    }
    if !simulated {
        return usage_error("CAN scanning requires --sim");
    }
    if clear_selected.is_some() || run_dir.is_some() {
        let (Some(addresses), Some(directory)) = (clear_selected, run_dir) else {
            return usage_error("--clear-selected and --run-dir must be used together");
        };
        if selection.is_some()
            || recording.is_some()
            || json
            || supported_codes
            || options.extended_session_fallback
        {
            return usage_error("--clear-selected accepts only --sim and --run-dir");
        }
        return clear_cli::run(addresses, directory).await;
    }
    if let Some(path) = recording {
        if selection.is_some() || json || supported_codes || options.extended_session_fallback {
            return usage_error("--record-log accepts only --sim and a new CSV path");
        }
        return match file_cli::save_simulated_log(path) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("axlescribe: --record-log: {error}");
                ExitCode::FAILURE
            }
        };
    }
    if matches!(selection, Some(SimSelection::ListModules)) && options.extended_session_fallback {
        return usage_error("--extended-session cannot be used with --list-modules");
    }
    if matches!(selection, Some(SimSelection::Benchmark)) && options.extended_session_fallback {
        return usage_error("--benchmark uses default session and timing options");
    }

    let (tester, car_end) = vbus::pair();
    let _car = match SimCar::start(car_end, sim::demo_car()) {
        Ok(car) => car,
        Err(error) => {
            eprintln!("axlescribe: could not start the simulated car: {error}");
            return ExitCode::FAILURE;
        }
    };

    let mut output = io::stdout();
    let result = match selection {
        Some(SimSelection::Benchmark) => sim_benchmark::run(tester, json, &mut output).await,
        None => run_simulation(tester, &options, json, &mut output).await,
        Some(SimSelection::ListModules) => {
            let result = list_modules(tester, &options).await;
            write_module_result(&mut output, &result, result.success(), json)
        }
        Some(SimSelection::Module(address)) => {
            let result = read_module(tester, &options, &address).await;
            if supported_codes {
                let report = sim::demo_supported_codes(result);
                write_module_result(&mut output, &report, report.success(), json)
            } else {
                write_module_result(&mut output, &result, result.success(), json)
            }
        }
    };
    match result {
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
        write!(output, "{SIMULATION_NOTICE}\n\n{report}")?;
    }
    Ok(if report.is_unreliable() {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

fn write_module_result(
    output: &mut impl Write,
    result: &(impl Display + serde::Serialize),
    success: bool,
    json: bool,
) -> io::Result<ExitCode> {
    if json {
        #[derive(serde::Serialize)]
        struct SimulationResult<'a, T> {
            source: Source,
            #[serde(flatten)]
            result: &'a T,
        }

        file_cli::write_json(
            output,
            &SimulationResult {
                source: Source::Simulation,
                result,
            },
        )?;
    } else {
        write!(output, "{SIMULATION_NOTICE}\n\n{result}")?;
    }
    Ok(if success {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}
