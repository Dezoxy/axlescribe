use csv::StringRecord;

use super::{HeaderRow, Signal, SignalColumn, SignalIdentity, optional_text};

const GROUPS: [&str; 3] = ["Group A:", "Group B:", "Group C:"];
const GROUP_WIDTH: usize = 5;
pub(super) const WIDTH: usize = 1 + GROUPS.len() * GROUP_WIDTH;

pub(super) fn is_date_row(row: &StringRecord) -> bool {
    matches!(
        cell(row, 2),
        "January"
            | "February"
            | "March"
            | "April"
            | "May"
            | "June"
            | "July"
            | "August"
            | "September"
            | "October"
            | "November"
            | "December"
    ) && row.iter().skip(5).all(|cell| cell.trim().is_empty())
        && cell(row, 4).split(':').count() == 3
        && cell(row, 4)
            .split(':')
            .all(|part| part.len() == 2 && part.bytes().all(|byte| byte.is_ascii_digit()))
}

pub(super) fn starts_header(row: &StringRecord) -> bool {
    if !cell(row, 0).is_empty() {
        return false;
    }
    let labels = GROUPS
        .iter()
        .enumerate()
        .filter(|&(slot, label)| cell(row, 1 + slot * GROUP_WIDTH) == *label)
        .count();
    // A single Group label can also be the literal text of an invalid timestamp.
    // The group heading has no field data in columns 2–4 of any group.
    labels > 1
        || (labels == 1
            && (0..GROUPS.len()).all(|slot| {
                (2..GROUP_WIDTH).all(|offset| cell(row, 1 + slot * GROUP_WIDTH + offset).is_empty())
            }))
}

pub(super) fn parse_header(header: &[HeaderRow]) -> Result<Vec<Signal>, (usize, &'static str)> {
    let [
        (groups_record, groups),
        names @ ..,
        (times_record, times),
        (units_record, units),
    ] = header
    else {
        return Err((header[0].0.line, "incomplete legacy measurement header"));
    };
    if !(1..=2).contains(&names.len()) {
        return Err((
            groups_record.line,
            "expected one or two legacy measurement name rows",
        ));
    }
    for (record, row) in header {
        if !record.valid_quotes {
            return Err((record.line, "malformed CSV quoting in measurement header"));
        }
        if row.iter().skip(WIDTH).any(|cell| !cell.trim().is_empty()) {
            return Err((record.line, "unexpected trailing legacy header cells"));
        }
    }
    if cell(units, 0) != "Marker" {
        return Err((units_record.line, "expected a legacy Marker and STAMP row"));
    }

    let mut signals = Vec::new();
    for (slot, label) in GROUPS.iter().enumerate() {
        let time = 1 + slot * GROUP_WIDTH;
        let raw_group = cell(groups, time + 1);
        match (cell(groups, time), raw_group) {
            ("", "") => continue,
            (slot_label, "Not Running") if slot_label == *label => continue,
            (slot_label, _) if slot_label == *label => {}
            _ => return Err((groups_record.line, "expected legacy Group A/B/C columns")),
        }
        let group = raw_group.strip_prefix('\'').unwrap_or(raw_group);
        if group.is_empty() || !group.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err((
                groups_record.line,
                "expected a printed measuring-block group number",
            ));
        }
        if cell(times, time) != "TIME" {
            return Err((times_record.line, "expected a legacy group TIME column"));
        }
        if cell(units, time) != "STAMP" || units.len() < time + GROUP_WIDTH {
            return Err((
                units_record.line,
                "expected STAMP and four legacy unit cells",
            ));
        }
        for field in 1..GROUP_WIDTH {
            let value = time + field;
            let name = names
                .iter()
                .map(|(_, row)| cell(row, value))
                .chain(std::iter::once(cell(times, value)))
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            signals.push(Signal {
                identity: SignalIdentity::Legacy {
                    group: group.to_owned(),
                    field,
                },
                name,
                unit: optional_text(cell(units, value)),
                column: SignalColumn { time, value },
            });
        }
    }
    if signals.is_empty() {
        return Err((
            groups_record.line,
            "no running legacy measuring-block groups",
        ));
    }
    Ok(signals)
}

fn cell(row: &StringRecord, column: usize) -> &str {
    row.get(column).unwrap_or_default().trim()
}
