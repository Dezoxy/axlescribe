//! File and output boundaries for the offline import command.
use axlescribe::{autoscan, report::DiagnosticReport};
use std::{
    ffi::OsString,
    fs::File,
    io::{self, Read, Write},
    path::Path,
    process::ExitCode,
};

pub fn emit_json(report: &DiagnosticReport) -> io::Result<()> {
    let mut out = io::stdout().lock();
    serde_json::to_writer_pretty(&mut out, report)?;
    writeln!(out)
}

fn import(path: &Path, json: bool) -> Result<bool, Box<dyn std::error::Error>> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take(autoscan::MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    let report = autoscan::parse(&bytes)?;
    if json {
        emit_json(&report)?;
    } else {
        write!(io::stdout().lock(), "{report}")?;
    }
    Ok(report.complete)
}

pub fn run(args: &[OsString]) -> ExitCode {
    let mut path = None;
    let mut json = false;
    let mut positional = false;
    for arg in args {
        if !positional && arg == "--" {
            positional = true;
            continue;
        }
        if !positional && arg == "--json" && !json {
            json = true;
            continue;
        }
        if !positional && (arg == "--help" || arg == "-h") {
            println!("{}", super::USAGE);
            return ExitCode::SUCCESS;
        }
        if (!positional && arg.to_string_lossy().starts_with('-'))
            || path.replace(Path::new(arg)).is_some()
        {
            eprintln!("Usage: axlescribe import [--json] <FILE>");
            return ExitCode::from(2);
        }
    }
    let Some(path) = path else {
        eprintln!("Usage: axlescribe import [--json] <FILE>");
        return ExitCode::from(2);
    };
    match import(path, json) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("axlescribe: import: {e}");
            ExitCode::FAILURE
        }
    }
}
