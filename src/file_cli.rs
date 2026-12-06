//! File and output boundaries for the offline file commands.
use axlescribe::{
    autoscan, block_map, clear_run, compare::compare, hex_trace, inspect::inspect, measurement_log,
    optical_report, profile, report::DiagnosticReport, workshop_html,
};
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::{
    ffi::OsString,
    fs::{self, DirBuilder, File, OpenOptions},
    io::{self, BufWriter, Read, Write},
    path::Path,
    process::ExitCode,
};

pub fn write_json(out: &mut impl Write, report: &impl serde::Serialize) -> io::Result<()> {
    serde_json::to_writer_pretty(&mut *out, report)?;
    writeln!(out)
}

fn load_bytes(path: &Path) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take(autoscan::MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn load(path: &Path) -> Result<DiagnosticReport, Box<dyn std::error::Error>> {
    Ok(autoscan::parse(&load_bytes(path)?)?)
}

fn write_report(
    out: &mut impl Write,
    report: &(impl serde::Serialize + std::fmt::Display),
    json: bool,
) -> io::Result<()> {
    if json {
        write_json(out, report)
    } else {
        write!(out, "{report}")
    }
}

fn save_report(
    destination: &Path,
    render: impl FnOnce(&mut BufWriter<File>) -> io::Result<()>,
) -> io::Result<()> {
    publish_report(destination, render).map_err(|error| {
        io::Error::new(
            error.kind(),
            format!("output '{}': {error}", destination.display()),
        )
    })
}

pub fn save_simulated_log(destination: &Path) -> io::Result<()> {
    save_report(destination, |out| {
        axlescribe::sim_measurement::record(out).map_err(io::Error::from)
    })
}

fn publish_report(
    destination: &Path,
    render: impl FnOnce(&mut BufWriter<File>) -> io::Result<()>,
) -> io::Result<()> {
    let name = destination
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "expected a file path"))?;
    let parent = destination.parent().expect("a file name has a parent path");
    let mut directory = DirBuilder::new();
    #[cfg(unix)]
    directory.mode(0o700);

    // Stage beside the destination so publication stays on the same filesystem.
    // An exclusive directory keeps concurrent writers' staging and cleanup separate.
    for attempt in 0..128 {
        let staging_name = format!(".axlescribe-{}-{attempt}", std::process::id());
        if name == staging_name.as_str() {
            continue;
        }
        let staging = parent.join(staging_name);
        match directory.create(&staging) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
        let temporary = staging.join("report");
        let result = (|| {
            let mut options = OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            options.mode(0o600);
            let mut out = BufWriter::new(options.open(&temporary)?);
            render(&mut out)?;
            out.flush()?;
            out.get_ref().sync_all()?;
            drop(out);
            // A hard link adds a new name atomically, even when a competing writer
            // creates a destination after this command starts.
            fs::hard_link(&temporary, destination)
        })();
        let _ = fs::remove_file(&temporary);
        let _ = fs::remove_dir(&staging);
        return result;
    }

    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "could not create a temporary report directory",
    ))
}

fn emit(
    report: &(impl serde::Serialize + std::fmt::Display),
    json: bool,
    output: Option<&Path>,
) -> io::Result<()> {
    match output {
        Some(path) => save_report(path, |out| write_report(out, report, json)),
        None => write_report(&mut io::stdout().lock(), report, json),
    }
}

fn execute(
    paths: &[&Path],
    json: bool,
    output: Option<&Path>,
) -> Result<bool, Box<dyn std::error::Error>> {
    match paths {
        [one] => {
            let report = load(one)?;
            emit(&report, json, output)?;
            Ok(report.complete)
        }
        [before, after] => {
            let before = load(before).map_err(|e| format!("before scan: {e}"))?;
            let after = load(after).map_err(|e| format!("after scan: {e}"))?;
            let result = compare(&before, &after)?;
            emit(&result, json, output)?;
            Ok(result.complete)
        }
        _ => unreachable!("argument count checked by caller"),
    }
}

fn execute_inspect(
    path: &Path,
    address: Option<&str>,
    json: bool,
    output: Option<&Path>,
) -> Result<bool, Box<dyn std::error::Error>> {
    let report = load(path)?;
    let result = inspect(&report, address);
    emit(&result, json, output)?;
    Ok(result.success())
}

fn load_block_map(path: &Path) -> Result<block_map::BlockMap, Box<dyn std::error::Error>> {
    Ok(block_map::parse(&load_bytes(path)?)?)
}

fn execute_block_map(
    paths: &[&Path],
    json: bool,
    output: Option<&Path>,
) -> Result<bool, Box<dyn std::error::Error>> {
    if let [before, after] = paths {
        let before = load_block_map(before).map_err(|e| format!("before map: {e}"))?;
        let after = load_block_map(after).map_err(|e| format!("after map: {e}"))?;
        let result = block_map::compare(&before, &after);
        emit(&result, json, output)?;
        Ok(result.complete)
    } else {
        let report = load_block_map(paths[0])?;
        emit(&report, json, output)?;
        Ok(report.complete)
    }
}

fn execute_replay_log(
    path: &Path,
    json: bool,
    output: Option<&Path>,
) -> Result<bool, Box<dyn std::error::Error>> {
    let report = measurement_log::parse(&load_bytes(path)?)?;
    emit(&report, json, output)?;
    Ok(report.complete)
}

fn execute_optical_report(
    path: &Path,
    json: bool,
    output: Option<&Path>,
) -> Result<bool, Box<dyn std::error::Error>> {
    let report = optical_report::parse(&load_bytes(path)?)?;
    emit(&report, json, output)?;
    Ok(report.complete)
}

fn execute_hex_trace(
    path: &Path,
    json: bool,
    output: Option<&Path>,
) -> Result<bool, Box<dyn std::error::Error>> {
    let report = hex_trace::parse(&load_bytes(path)?)?;
    emit(&report, json, output)?;
    Ok(report.complete)
}

fn execute_inspect_profile(
    path: &Path,
    selector: &str,
    json: bool,
    output: Option<&Path>,
) -> Result<bool, Box<dyn std::error::Error>> {
    let report = profile::inspect(&load_bytes(path)?, selector)?;
    emit(&report, json, output)?;
    Ok(report.success())
}

fn execute_preview(
    path: &Path,
    output: &Path,
    no_branding: bool,
) -> Result<bool, Box<dyn std::error::Error>> {
    let report = load(path)?;
    let name = if no_branding {
        None
    } else {
        crate::workshop_config::load_name()?
    };
    save_report(output, |out| {
        write!(out, "{}", workshop_html::render(&report, name.as_deref()))
    })?;
    Ok(report.complete)
}

pub fn run(mode: &str, args: &[OsString]) -> ExitCode {
    let preview = mode == "preview";
    let (min, max, operands) = match mode {
        "inspect-clear-run" => (1, 1, "<DIR>"),
        "compare" | "compare-block-maps" => (2, 2, "<BEFORE> <AFTER>"),
        "inspect" => (1, 2, "<FILE> [<ADDRESS>]"),
        "inspect-profile" => (2, 2, "<FILE> <CODE>"),
        _ => (1, 1, "<FILE>"),
    };
    let mut paths = Vec::new();
    let mut json = false;
    let mut no_branding = false;
    let mut output = None;
    let mut positional = false;
    let mut args = args.iter();
    let usage_error = || {
        if preview {
            eprintln!("Usage: axlescribe preview [--no-branding] <FILE> --output <NEW.html>");
        } else {
            eprintln!("Usage: axlescribe {mode} [--json] [--output <PATH>] {operands}");
        }
        ExitCode::from(2)
    };
    while let Some(arg) = args.next() {
        if !positional && arg == "--" {
            positional = true;
            continue;
        }
        if !positional && !preview && arg == "--json" && !json {
            json = true;
            continue;
        }
        if !positional && preview && arg == "--no-branding" && !no_branding {
            no_branding = true;
            continue;
        }
        if !positional && arg == "--output" && output.is_none() {
            let Some(path) = args
                .next()
                .filter(|path| !path.as_encoded_bytes().starts_with(b"-"))
            else {
                return usage_error();
            };
            output = Some(Path::new(path));
            continue;
        }
        if !positional && (arg == "--help" || arg == "-h") {
            println!("{}", super::USAGE);
            return ExitCode::SUCCESS;
        }
        if (!positional && arg.as_encoded_bytes().starts_with(b"-")) || paths.len() == max {
            return usage_error();
        }
        paths.push(Path::new(arg));
    }
    if paths.len() < min {
        return usage_error();
    }
    let result = if preview {
        let Some(output) = output else {
            return usage_error();
        };
        execute_preview(paths[0], output, no_branding)
    } else if mode == "inspect" {
        let address = match paths.get(1) {
            Some(arg) => match arg.to_str().and_then(autoscan::normalize_address) {
                Some(address) => Some(address),
                None => {
                    eprintln!(
                        "axlescribe: inspect: address must be two or four hexadecimal digits"
                    );
                    return ExitCode::from(2);
                }
            },
            None => None,
        };
        execute_inspect(paths[0], address.as_deref(), json, output)
    } else if matches!(mode, "inspect-block-map" | "compare-block-maps") {
        execute_block_map(&paths, json, output)
    } else if mode == "inspect-profile" {
        let Some(selector) = paths[1].to_str().and_then(profile::normalize_selector) else {
            eprintln!("axlescribe: inspect-profile: expected a valid chassis profile code");
            return usage_error();
        };
        execute_inspect_profile(paths[0], &selector, json, output)
    } else if mode == "replay-log" {
        execute_replay_log(paths[0], json, output)
    } else if mode == "inspect-clear-run" {
        inspect_clear_run(paths[0], json, output)
    } else if mode == "inspect-optical-report" {
        execute_optical_report(paths[0], json, output)
    } else if mode == "inspect-hex-trace" {
        execute_hex_trace(paths[0], json, output)
    } else {
        execute(&paths, json, output)
    };
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("axlescribe: {mode}: {e}");
            ExitCode::FAILURE
        }
    }
}

fn inspect_clear_run(
    directory: &Path,
    json: bool,
    output: Option<&Path>,
) -> Result<bool, Box<dyn std::error::Error>> {
    let report = clear_run::inspect(directory)?;
    emit(&report, json, output)?;
    Ok(report.success())
}
