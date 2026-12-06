//! Offline importer for English VCDS Auto-Scan text. No vehicle or catalog I/O.

use crate::report::{
    Controller, DiagnosticReport, Fault, FaultRead, Field, ReadState, SavedSubsystem, Source,
};
use std::{borrow::Cow, collections::BTreeMap};

pub const MAX_BYTES: usize = 16 * 1024 * 1024;

pub(crate) fn decode(bytes: &[u8]) -> Result<Cow<'_, str>, &'static str> {
    if bytes.len() > MAX_BYTES {
        return Err("report exceeds 16 MiB");
    }
    let bytes = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes);
    if bytes
        .iter()
        .any(|&b| b < 32 && !matches!(b, b'\r' | b'\n' | b'\t'))
    {
        return Err("expected plain text in UTF-8 or Windows-1252");
    }
    let text = match std::str::from_utf8(bytes) {
        Ok(s) => Cow::Borrowed(s),
        Err(_) => {
            const CP1252: [char; 32] = [
                '€', '�', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '�', 'Ž', '�',
                '�', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '�', 'ž', 'Ÿ',
            ];
            Cow::Owned(
                bytes
                    .iter()
                    .map(|&b| match b {
                        0x80..=0x9f => CP1252[usize::from(b - 0x80)],
                        _ => char::from(b),
                    })
                    .collect(),
            )
        }
    };
    if text
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return Err("unexpected control character in report");
    }
    Ok(text)
}

/// Normalize a two- or four-digit hexadecimal controller address.
pub fn normalize_address(s: &str) -> Option<String> {
    (matches!(s.len(), 2 | 4) && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| s.to_ascii_uppercase())
}

fn value(s: &str) -> Option<String> {
    let s = s.trim();
    (!s.is_empty()).then(|| s.to_owned())
}

fn end_line(s: &str) -> bool {
    s.starts_with("End---") || s.starts_with("End(")
}

fn sae_code(code: &str) -> bool {
    code.len() == 5
        && matches!(code.as_bytes()[0], b'P' | b'C' | b'B' | b'U')
        && code.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
}

fn dtc_start(s: &str) -> Option<(&str, &str)> {
    let (code, description) = s.split_once(" - ")?;
    (sae_code(code) || ((4..=8).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_digit())))
        .then_some((code, description.trim()))
}

const IDENTIFICATION_FIELDS: &[&str] = &[
    "Part No SW:",
    "Part No:",
    "HW:",
    "Component:",
    "ASAM Dataset:",
    "Revision:",
    "Coding:",
    "Serial number:",
    "Labels:",
    "ROD:",
];

fn identification_fields(mut line: &str) -> impl Iterator<Item = (&str, Option<String>)> {
    std::iter::from_fn(move || {
        let key = IDENTIFICATION_FIELDS
            .iter()
            .copied()
            .find(|key| line.starts_with(key))?;
        let rest = &line[key.len()..];
        let trailing: &[&str] = match key {
            "Part No SW:" | "Part No:" => &["HW:", "Labels:"],
            "HW:" => &["Labels:"],
            "Revision:" => &["Serial number:"],
            _ => &[],
        };
        let next = trailing
            .iter()
            .filter_map(|key| field_marker(rest, key))
            .min()
            .unwrap_or(rest.len());
        line = &rest[next..];
        Some((key, value(&rest[..next])))
    })
}

fn field_marker(line: &str, key: &str) -> Option<usize> {
    line.match_indices(key)
        .find(|(index, _)| *index == 0 || line[..*index].ends_with(char::is_whitespace))
        .map(|(index, _)| index)
}

fn subsystem_heading(line: &str) -> Option<(&str, &str)> {
    let line = line.trim_start();
    let number_end = line
        .bytes()
        .position(|b| !b.is_ascii_digit())
        .unwrap_or(line.len());
    let (number, tail) = line.split_at(number_end);
    if number.is_empty() || !tail.starts_with([' ', '\t', ':', '-']) && !tail.is_empty() {
        return None;
    }
    let tail = tail.trim_start();
    let body = tail.strip_prefix([':', '-']).map_or(tail, str::trim_start);
    if body.is_empty()
        || IDENTIFICATION_FIELDS
            .iter()
            .any(|key| body.starts_with(key))
    {
        Some((number, body))
    } else {
        None
    }
}

fn read_section<'a>(lines: impl Iterator<Item = &'a str>, c: &mut Controller) -> bool {
    let mut fields = true;
    let mut records: Vec<Fault> = Vec::new();
    let mut declared = None;
    let mut clean = false;
    let mut unreachable = false;
    let mut inconsistent = false;
    let mut in_subsystems = false;
    let mut subsystem_index = None;
    for line in lines {
        let s = line.trim();
        if s.is_empty() || s.bytes().all(|b| b == b'-') {
            continue;
        }
        if s.starts_with("Cannot be reached") {
            unreachable = true;
            continue;
        }
        if s == "No fault code found." || s == "No fault code found" {
            clean = true;
            continue;
        }
        if let Some((n, rest)) = s.split_once(' ')
            && matches!(rest, "Fault Found:" | "Faults Found:")
        {
            if declared.is_some() {
                inconsistent = true;
            }
            declared = n.parse().ok();
            inconsistent |= declared.is_none();
            fields = false;
            continue;
        }
        if declared.is_some() {
            if let Some((code, description)) = dtc_start(s) {
                records.push(Fault {
                    code: code.into(),
                    sae_code: sae_code(code).then(|| code.to_owned()),
                    description: value(description),
                    details: Vec::new(),
                    status: None,
                    freeze_frames: Vec::new(),
                });
            } else if let Some(fault) = records.last_mut() {
                if let Some(code) = s.split_whitespace().next().filter(|v| sae_code(v)) {
                    fault.sae_code = Some(code.to_owned());
                    if let Some((_, tail)) = s.split_once('[')
                        && let Some((flags, _)) = tail.split_once(']')
                    {
                        fault.status = value(flags);
                    }
                }
                if s == "Freeze Frame:" {
                    fault.freeze_frames.push(Vec::new());
                    continue;
                }
                if let Some(status) = s.strip_prefix("Fault Status:") {
                    fault.status = value(status);
                }
                if let Some(frame) = fault.freeze_frames.last_mut() {
                    let (name, v) = s.split_once(':').unwrap_or(("", s));
                    frame.push(Field {
                        name: name.trim().into(),
                        value: v.trim().into(),
                    });
                } else {
                    fault.details.push(s.into());
                }
            }
            continue;
        }
        if !fields {
            continue;
        }
        let mut field_line = s;
        if let Some(tail) = s.strip_prefix("Subsystem")
            && (tail.is_empty() || tail.starts_with([' ', '\t', ':', '-']))
        {
            in_subsystems = true;
            subsystem_index = None;
            let Some((number, body)) = subsystem_heading(tail) else {
                continue;
            };
            let saved = c.saved_identification.get_or_insert_default();
            subsystem_index = Some(saved.subsystems.len());
            saved.subsystems.push(SavedSubsystem {
                number: number.to_owned(),
                ..SavedSubsystem::default()
            });
            field_line = body;
        }
        if !IDENTIFICATION_FIELDS
            .iter()
            .any(|key| field_line.starts_with(key))
            && let Some(index) = field_marker(field_line, "Serial number:")
        {
            field_line = &field_line[index..];
        }
        for (key, v) in identification_fields(field_line) {
            if in_subsystems {
                let Some(child) = subsystem_index
                    .and_then(|index| c.saved_identification.as_mut()?.subsystems.get_mut(index))
                else {
                    continue;
                };
                match key {
                    "Part No SW:" | "Part No:" => child.part_number = v,
                    "HW:" => child.hardware_number = v,
                    "Component:" => child.component = v,
                    "ASAM Dataset:" => child.asam_dataset = v,
                    "Revision:" => child.revision = v,
                    "Coding:" => child.coding = v,
                    "Serial number:" => child.serial_number = v,
                    "Labels:" => child.label = v,
                    "ROD:" => child.rod = v,
                    _ => {}
                }
            } else {
                match key {
                    "Part No SW:" | "Part No:" => c.identification.part_number = v,
                    "HW:" => c.identification.hardware_number = v,
                    "Component:" => c.identification.system_name = v,
                    "ASAM Dataset:" => c.identification.odx_name = v,
                    "Serial number:" => c.serial_number = v,
                    "Revision:" | "Labels:" | "ROD:" | "Coding:" if v.is_some() => {
                        let saved = c.saved_identification.get_or_insert_default();
                        match key {
                            "Revision:" => saved.revision = v,
                            "Coding:" => saved.coding = v,
                            "Labels:" => saved.label = v,
                            "ROD:" => saved.rod = v,
                            _ => {}
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    let count_matches = declared == Some(records.len()) && !clean && !unreachable && !inconsistent;
    c.faults = if clean && declared.is_none() && !unreachable && !inconsistent {
        FaultRead::Read(Vec::new())
    } else if count_matches {
        FaultRead::Read(records)
    } else if declared.is_some() {
        FaultRead::Partial(records)
    } else {
        FaultRead::Unknown
    };
    c.read = if unreachable {
        ReadState::Unreachable
    } else if matches!(c.faults, FaultRead::Read(_)) {
        ReadState::Responded
    } else {
        ReadState::Incomplete
    };
    c.read == ReadState::Responded
}

/// Parse one report. A recognized, interrupted scan returns its available evidence.
pub fn parse(bytes: &[u8]) -> Result<DiagnosticReport, &'static str> {
    let text = decode(bytes)?;
    let mut report = DiagnosticReport {
        schema_version: 1,
        source: Source::VcdsAutoScan,
        vin: None,
        license_plate: None,
        chassis: None,
        planned_addresses: Vec::new(),
        complete: false,
        warnings: Vec::new(),
        controllers: Vec::new(),
    };
    let mut controllers = BTreeMap::<String, Controller>::new();
    let mut lines = text.lines().map(str::trim_end).peekable();
    let mut version = false;
    let mut scan = false;
    let mut finished = false;
    let mut sections = 0;
    while let Some(line) = lines.next() {
        let s = line.trim_start();
        if s.starts_with("VCDS Version:") || s.starts_with("VCDS Version ") {
            if version {
                return Err("multiple reports in one file");
            }
            version = true;
        } else if let Some(v) = s.strip_prefix("VIN:") {
            let vin = v.split("License Plate:").next().unwrap_or(v);
            let vin = vin.split("Mileage:").next().unwrap_or(vin);
            if report.vin.is_none() {
                report.vin = value(vin);
            }
            if let Some((_, plate)) = v.split_once("License Plate:") {
                report.license_plate = value(plate).or(report.license_plate);
            }
        } else if let Some(v) = s.strip_prefix("Chassis Type:") {
            report.chassis = value(v);
        } else if let Some(list) = s.strip_prefix("Scan:") {
            scan = true;
            report
                .planned_addresses
                .extend(list.split_whitespace().filter_map(normalize_address));
            while let Some(next) = lines.next_if(|l| {
                !l.trim().is_empty()
                    && l.starts_with(char::is_whitespace)
                    && l.split_whitespace().all(|v| normalize_address(v).is_some())
            }) {
                report
                    .planned_addresses
                    .extend(next.split_whitespace().filter_map(normalize_address));
            }
        } else if s.contains("Function not supported by the gateway") {
            scan = true;
            report.warnings.push("Gateway discovery failed".into());
        } else if s.starts_with("Scan interrupted") {
            report.warnings.push("Scan interrupted".into());
        } else if end_line(s) {
            finished = true;
        } else if let Some(v) = s.strip_prefix("Address ") {
            scan = true;
            let Some((code, header)) = v
                .split_once(':')
                .and_then(|(raw, h)| Some((normalize_address(raw.trim())?, h)))
            else {
                report.warnings.push("Malformed controller heading".into());
                continue;
            };
            let (name, label) = header
                .split_once("Labels:")
                .map_or((header, None), |(n, label)| (n, value(label)));
            let name = name.trim();
            let c = controllers.entry(code.clone()).or_default();
            if c.read != ReadState::ListedOnly {
                report
                    .warnings
                    .push(format!("Duplicate controller section {code}"));
                c.read = ReadState::Incomplete;
                if let FaultRead::Read(records) = &mut c.faults {
                    c.faults = FaultRead::Partial(std::mem::take(records));
                }
                continue;
            }
            c.address = Some(code.clone());
            if !name.is_empty() {
                c.name = name.to_owned();
            }
            if label.is_some() {
                c.saved_identification.get_or_insert_default().label = label;
            }
            sections += 1;
            let block = std::iter::from_fn(|| {
                lines.next_if(|l| {
                    !l.trim_start().starts_with("Address ")
                        && !end_line(l.trim())
                        && !l.trim_start().starts_with("VCDS Version")
                        && !l.trim_start().starts_with("Scan interrupted")
                        && !l.contains("Function not supported by the gateway")
                })
            });
            if !read_section(block, c) {
                report
                    .warnings
                    .push(format!("Controller {code} could not be fully read"));
            }
        } else if let Some((target, status)) = s.split_once("-- Status:")
            && let Some((raw, name)) = target.split_once('-')
            && let Some(code) = normalize_address(raw)
        {
            let c = controllers.entry(code.clone()).or_default();
            c.address = Some(code);
            c.name = name.trim().into();
            c.gateway_status = value(status);
        }
    }
    if !version || !scan {
        return Err("unrecognized English VCDS Auto-Scan");
    }
    if !finished {
        report.warnings.push("Missing end of scan".into());
    }
    if sections == 0 {
        report.warnings.push("No controller sections".into());
    }
    report.complete = report.warnings.is_empty();
    report.controllers = controllers.into_values().collect();
    Ok(report)
}
