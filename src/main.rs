use std::process::ExitCode;

use axlescribe::scan::{ScanOptions, scan};
use axlescribe::sim::{self, SimCar};
use axlescribe::vbus;

const USAGE: &str = "\
AxleScribe: read-only diagnostic scan for Volkswagen group MQB cars

Usage: axlescribe --sim [--extended-session]

  --sim                Scan the built-in simulated car. Required for now:
                       no hardware adapter is supported yet.
  --extended-session   Let the scan open the extended diagnostic session on a
                       module that refuses a read in the default one. Never on
                       a moving car.
  -h, --help           Show this help.

Exit status: 0 when a module answered and none failed outright; 1 when
nothing answered or a module answered and then gave nothing usable; 2 for a
usage error. Exit 0 does not mean every field or fault list was read: look
for 'incomplete' and 'faults not read' in the report.
";

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let mut simulated = false;
    let mut options = ScanOptions::default();
    for argument in std::env::args().skip(1) {
        match argument.as_str() {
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

    println!("SIMULATED CAR: every value below is invented.\n");
    let report = scan(tester, &options).await;
    print!("{report}");
    if report.is_unreliable() {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
