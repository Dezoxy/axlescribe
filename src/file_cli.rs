//! File and output boundaries for the offline file commands.
use axlescribe::{autoscan, compare::compare, report::DiagnosticReport};
use std::{
    ffi::OsString,
    fs::File,
    io::{self, Read, Write},
    path::Path,
    process::ExitCode,
};

pub fn emit_json(report: &impl serde::Serialize) -> io::Result<()> {
    let mut out = io::stdout().lock();
    serde_json::to_writer_pretty(&mut out, report)?;
    writeln!(out)
}

fn load(path: &Path) -> Result<DiagnosticReport, Box<dyn std::error::Error>> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take(autoscan::MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    Ok(autoscan::parse(&bytes)?)
}

fn emit(report: &(impl serde::Serialize + std::fmt::Display), json: bool) -> io::Result<()> {
    if json {
        emit_json(report)
    } else {
        write!(io::stdout().lock(), "{report}")
    }
}

fn execute(paths: &[&Path], json: bool) -> Result<bool, Box<dyn std::error::Error>> {
    match paths {
        [one] => {
            let report = load(one)?;
            emit(&report, json)?;
            Ok(report.complete)
        }
        [before, after] => {
            let before = load(before).map_err(|e| format!("before scan: {e}"))?;
            let after = load(after).map_err(|e| format!("after scan: {e}"))?;
            let result = compare(&before, &after)?;
            emit(&result, json)?;
            Ok(result.complete)
        }
        _ => unreachable!("argument count checked by caller"),
    }
}

pub fn run(mode: &str, args: &[OsString]) -> ExitCode {
    let (count, operands) = if mode == "compare" {
        (2, "<BEFORE> <AFTER>")
    } else {
        (1, "<FILE>")
    };
    let mut paths = Vec::new();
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
        if (!positional && arg.to_string_lossy().starts_with('-')) || paths.len() == count {
            eprintln!("Usage: axlescribe {mode} [--json] {operands}");
            return ExitCode::from(2);
        }
        paths.push(Path::new(arg));
    }
    if paths.len() != count {
        eprintln!("Usage: axlescribe {mode} [--json] {operands}");
        return ExitCode::from(2);
    }
    match execute(&paths, json) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("axlescribe: {mode}: {e}");
            ExitCode::FAILURE
        }
    }
}
