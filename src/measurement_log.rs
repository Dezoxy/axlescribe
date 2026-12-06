//! Offline replay of saved VCDS measurement logs.

mod legacy;

use std::{cmp::Ordering, fmt};

use csv::StringRecord;
use serde::Serialize;

use crate::csv_records::{RecordStart, Records};

#[derive(Debug, Serialize)]
pub struct MeasurementLog {
    schema_version: u8,
    source: &'static str,
    pub complete: bool,
    warnings: Vec<String>,
    sections: Vec<Section>,
}

#[derive(Debug, Default, Serialize)]
struct Section {
    #[serde(skip)]
    header_line: usize,
    #[serde(skip)]
    required_width: usize,
    #[serde(skip)]
    max_width: usize,
    signals: Vec<Signal>,
    readings: Vec<Reading>,
    untimed: Vec<Untimed>,
    markers: Vec<Marker>,
}

#[derive(Debug, Serialize)]
struct Signal {
    #[serde(flatten)]
    identity: SignalIdentity,
    name: String,
    unit: Option<String>,
    #[serde(skip)]
    column: SignalColumn,
}

#[derive(Debug, Serialize)]
#[serde(untagged)]
enum SignalIdentity {
    Named { id: String },
    Legacy { group: String, field: usize },
}

#[derive(Debug)]
struct SignalColumn {
    time: usize,
    value: usize,
}

type HeaderRow = (RecordStart, StringRecord);

#[derive(Debug, Serialize)]
struct Reading {
    signal: usize,
    time: String,
    value: Option<String>,
    row: usize,
}

#[derive(Debug, Serialize)]
struct Untimed {
    signal: usize,
    row: usize,
    value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    time: Option<String>,
}

#[derive(Debug, Serialize)]
struct Marker {
    row: usize,
    value: String,
}

/// Read a saved VCDS measurement log without consulting a vehicle or catalog.
pub fn parse(bytes: &[u8]) -> Result<MeasurementLog, String> {
    let text = crate::autoscan::decode(bytes)?;
    let mut records = Records::new(text.as_bytes());
    let mut row = StringRecord::new();
    let mut log = MeasurementLog {
        schema_version: 1,
        source: "vcds_measurement_log",
        complete: false,
        warnings: Vec::new(),
        sections: Vec::new(),
    };

    let mut preamble = None;
    let mut header: Vec<HeaderRow> = Vec::new();
    let mut legacy_header = false;
    let mut current_section = None;
    let mut recognized = false;
    while let Some(record) = records.read(&mut row)? {
        let preamble_start = starts_preamble(&row);
        let legacy_columns = legacy::starts_header(&row);
        let marker_header = row.get(0).is_some_and(|cell| cell.trim() == "Marker");
        let named_columns = marker_header
            && row
                .iter()
                .skip(2)
                .step_by(2)
                .any(|cell| cell.trim().starts_with("Loc."));
        let time_columns = named_columns
            && (1..row.len()).step_by(2).any(|column| {
                row[column].trim() == "TIME"
                    && row
                        .get(column + 1)
                        .is_some_and(|cell| cell.trim().starts_with("Loc. "))
            });
        let starts_header = legacy_columns
            || (marker_header && ((named_columns && time_columns) || preamble.is_some()));
        if preamble_start || starts_header {
            if let Some((start, _)) = header.first() {
                warn(
                    &mut log.warnings,
                    start.line,
                    "incomplete measurement header",
                );
            }
            header.clear();
            current_section = None;
            if preamble_start {
                if let Some(start) = preamble.replace(record.line) {
                    warn(&mut log.warnings, start, "missing measurement header");
                }
            } else {
                preamble = None;
                if named_columns || legacy_columns {
                    recognized = true;
                    legacy_header = legacy_columns;
                    header.push((record, row.clone()));
                } else {
                    warn(
                        &mut log.warnings,
                        record.line,
                        "expected named VCDS measurement columns",
                    );
                }
            }
        } else if !header.is_empty() {
            header.push((record, row.clone()));
            let header_complete = if legacy_header {
                marker_header || header.len() == 5
            } else {
                header.len() == 3
            };
            if header_complete {
                let parsed = if legacy_header {
                    legacy::parse_header(&header)
                } else {
                    parse_header(&header)
                };
                match parsed {
                    Ok(signals) => {
                        current_section = Some(log.sections.len());
                        let required_width = signals.last().unwrap().column.value + 1;
                        log.sections.push(Section {
                            header_line: header[0].0.line,
                            required_width,
                            max_width: if legacy_header {
                                legacy::WIDTH
                            } else {
                                required_width
                            },
                            signals,
                            ..Section::default()
                        });
                    }
                    Err((line, reason)) => warn(&mut log.warnings, line, reason),
                }
                header.clear();
            }
        } else if let Some(index) = current_section {
            parse_row(&mut log.sections[index], &row, &record, &mut log.warnings);
        }
    }

    if !recognized {
        return Err("expected a VCDS measurement log header".to_owned());
    }
    if let Some((line, _)) = header.first() {
        warn(
            &mut log.warnings,
            line.line,
            "incomplete measurement header",
        );
    }
    if let Some(line) = preamble {
        warn(&mut log.warnings, line, "missing measurement header");
    }

    for section in &mut log.sections {
        if section.readings.is_empty() && section.untimed.is_empty() {
            warn(
                &mut log.warnings,
                section.header_line,
                "no measurement observations",
            );
        }
        section.readings.sort_unstable_by(|a, b| {
            compare_seconds(&a.time, &b.time)
                .then_with(|| a.row.cmp(&b.row))
                .then_with(|| a.signal.cmp(&b.signal))
        });
    }
    log.complete = log.warnings.is_empty();
    Ok(log)
}

fn starts_preamble(row: &StringRecord) -> bool {
    matches!(
        row.get(0).map(str::trim),
        Some("Monday" | "Tuesday" | "Wednesday" | "Thursday" | "Friday" | "Saturday" | "Sunday")
    ) && row.get(4).is_some_and(|cell| cell.contains(':'))
        && (legacy::is_date_row(row)
            || row
                .get(5)
                .is_some_and(|cell| cell.trim_start().starts_with("VCDS")))
        && row
            .get(1)
            .is_some_and(|day| day.trim().parse::<u8>().is_ok())
        && row
            .get(3)
            .is_some_and(|year| year.trim().parse::<u16>().is_ok())
}

fn parse_header(header: &[HeaderRow]) -> Result<Vec<Signal>, (usize, &'static str)> {
    let [
        (columns_record, columns),
        (names_record, names),
        (units_record, units),
    ] = header
    else {
        unreachable!("parse_header requires three rows");
    };
    for record in [columns_record, names_record, units_record] {
        if !record.valid_quotes {
            return Err((record.line, "malformed CSV quoting in measurement header"));
        }
    }
    let columns_line = columns_record.line;
    let names_line = names_record.line;
    let units_line = units_record.line;
    let width = (0..columns.len())
        .rev()
        .find(|&index| !columns[index].trim().is_empty())
        .map_or(0, |index| index + 1);
    if width < 3 || width.is_multiple_of(2) {
        return Err((columns_line, "expected TIME and Loc. column pairs"));
    }
    if names.get(0).is_none_or(|cell| !cell.trim().is_empty())
        || names.iter().skip(width).any(|cell| !cell.trim().is_empty())
    {
        return Err((names_line, "expected STAMP and measurement name columns"));
    }
    if units.len() < width
        || units.get(0).is_none_or(|cell| !cell.trim().is_empty())
        || units.iter().skip(width).any(|cell| !cell.trim().is_empty())
    {
        return Err((units_line, "expected a measurement unit row"));
    }
    (1..width)
        .step_by(2)
        .map(|column| {
            let id = columns[column + 1]
                .trim()
                .strip_prefix("Loc. ")
                .map(str::trim)
                .filter(|id| !id.is_empty())
                .filter(|_| columns[column].trim() == "TIME")
                .ok_or((columns_line, "expected TIME and Loc. column pairs"))?;
            let name = names
                .get(column + 1)
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .filter(|_| names.get(column).map(str::trim) == Some("STAMP"))
                .ok_or((names_line, "expected STAMP and measurement name columns"))?;
            if !units[column].trim().is_empty() {
                return Err((units_line, "expected blank timestamp unit cells"));
            }
            Ok(Signal {
                identity: SignalIdentity::Named { id: id.to_owned() },
                name: name.to_owned(),
                unit: optional_text(units[column + 1].trim()),
                column: SignalColumn {
                    time: column,
                    value: column + 1,
                },
            })
        })
        .collect()
}

fn parse_row(
    section: &mut Section,
    row: &StringRecord,
    record: &RecordStart,
    warnings: &mut Vec<String>,
) {
    if !record.valid_quotes {
        warn(warnings, record.line, "malformed CSV quoting");
        return;
    }
    if row.len() < section.required_width {
        warn(warnings, record.line, "short measurement row");
    }
    if row
        .iter()
        .skip(section.max_width)
        .any(|cell| !cell.trim().is_empty())
    {
        warn(
            warnings,
            record.line,
            "unexpected trailing measurement cells",
        );
    }
    if let Some(value) = row.get(0).and_then(optional_text) {
        section.markers.push(Marker {
            row: record.line,
            value,
        });
    }

    for (index, definition) in section.signals.iter().enumerate() {
        let column = &definition.column;
        if column.time >= row.len() {
            break;
        }
        let signal = index + 1;
        let time = row.get(column.time).and_then(optional_text);
        let value = row.get(column.value).and_then(optional_text);
        if let Some(time) = time.as_ref().filter(|time| valid_seconds(time)) {
            section.readings.push(Reading {
                signal,
                time: time.clone(),
                value,
                row: record.line,
            });
        } else {
            if time.is_some() {
                warn(
                    warnings,
                    record.line,
                    &format!("invalid timestamp for signal {signal}"),
                );
            } else if value.is_some() {
                warn(
                    warnings,
                    record.line,
                    &format!("missing timestamp for signal {signal}"),
                );
            }
            section.untimed.push(Untimed {
                signal,
                row: record.line,
                value,
                time,
            });
        }
    }
}

fn warn(warnings: &mut Vec<String>, line: usize, reason: &str) {
    warnings.push(format!("line {line}: {reason}"));
}

fn optional_text(cell: &str) -> Option<String> {
    (!cell.trim().is_empty()).then(|| cell.to_owned())
}

fn valid_seconds(time: &str) -> bool {
    let (whole, fraction) = time.trim().split_once('.').unwrap_or((time.trim(), ""));
    !whole.is_empty()
        && whole.bytes().all(|byte| byte.is_ascii_digit())
        && fraction.bytes().all(|byte| byte.is_ascii_digit())
        && !time.trim().ends_with('.')
}

fn compare_seconds(a: &str, b: &str) -> Ordering {
    fn parts(time: &str) -> (&str, &str) {
        let time = time.trim();
        let (whole, fraction) = time.split_once('.').unwrap_or((time, ""));
        (
            whole.trim_start_matches('0'),
            fraction.trim_end_matches('0'),
        )
    }

    let (a_whole, a_fraction) = parts(a);
    let (b_whole, b_fraction) = parts(b);
    a_whole
        .len()
        .cmp(&b_whole.len())
        .then_with(|| a_whole.cmp(b_whole))
        .then_with(|| a_fraction.cmp(b_fraction))
}

impl fmt::Display for MeasurementLog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "Source: VCDS measurement log")?;
        let status = if self.complete {
            "complete"
        } else {
            "incomplete"
        };
        writeln!(f, "Report: {status}")?;
        for (index, section) in self.sections.iter().enumerate() {
            writeln!(f, "\nSection {}", index + 1)?;
            for (index, signal) in section.signals.iter().enumerate() {
                write!(f, "  Signal {}: ", index + 1)?;
                match &signal.identity {
                    SignalIdentity::Named { id } => write!(f, "{id:?}")?,
                    SignalIdentity::Legacy { group, field } => {
                        write!(f, "Group {group} field {field}")?
                    }
                }
                write!(f, " {:?}", signal.name)?;
                if let Some(unit) = &signal.unit {
                    write!(f, " [{unit:?}]")?;
                }
                writeln!(f)?;
            }
            for reading in &section.readings {
                writeln!(
                    f,
                    "  {} s, row {}, signal {}: {}",
                    reading.time.trim(),
                    reading.row,
                    reading.signal,
                    display_value(reading.value.as_deref())
                )?;
            }
            for reading in &section.untimed {
                write!(
                    f,
                    "  Untimed, row {}, signal {}: {}",
                    reading.row,
                    reading.signal,
                    display_value(reading.value.as_deref())
                )?;
                if let Some(time) = &reading.time {
                    write!(f, " (invalid timestamp {time:?})")?;
                }
                writeln!(f)?;
            }
            for marker in &section.markers {
                writeln!(f, "  Marker, row {}: {:?}", marker.row, marker.value)?;
            }
        }
        for warning in &self.warnings {
            writeln!(f, "Warning: {warning}")?;
        }
        Ok(())
    }
}

fn display_value(value: Option<&str>) -> String {
    value.map_or_else(|| "(missing)".to_owned(), |value| format!("{value:?}"))
}
