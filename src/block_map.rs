//! Offline importer and comparison for VCDS classic measuring-block CSV maps.

mod comparison;

pub use comparison::{BlockMapComparison, compare};

use std::fmt;

use csv::StringRecord;
use serde::Serialize;

use crate::csv_records::Records;

const HEADER: [&str; 9] = [
    "Group",
    "Field 1",
    "Data type",
    "Field 2",
    "Data type",
    "Field 3",
    "Data type",
    "Field 4",
    "Data type",
];

#[derive(Debug, Serialize)]
pub struct BlockMap {
    schema_version: u8,
    source: &'static str,
    controller: String,
    date: [String; 5],
    pub complete: bool,
    warnings: Vec<String>,
    groups: Vec<Group>,
}

#[derive(Debug, Serialize)]
struct Group {
    group: String,
    fields: Vec<Field>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
struct Field {
    value: String,
    data_type: String,
}

/// Parse a saved map, retaining valid groups even when individual rows fail.
pub fn parse(bytes: &[u8]) -> Result<BlockMap, String> {
    let text = crate::autoscan::decode(bytes)?;
    let mut records = Records::new(text.as_bytes());
    let mut row = StringRecord::new();

    let controller_row = records.required(&mut row, "controller metadata")?;
    if row.len() != 1 || row[0].trim().is_empty() {
        return Err(format!(
            "line {}: expected one controller metadata cell",
            controller_row.line
        ));
    }
    let controller = row[0].to_owned();

    let date_row = records.required(&mut row, "printed date and time")?;
    if row.len() != 5 || row.iter().any(|cell| cell.trim().is_empty()) {
        return Err(format!(
            "line {}: expected five printed date and time cells",
            date_row.line
        ));
    }
    let date = std::array::from_fn(|i| row[i].to_owned());

    let header = records.required(&mut row, "classic measuring-block header")?;
    if header.blank_lines == 0
        || !without_trailing_delimiter(&row, header.trailing_delimiter).eq(HEADER)
    {
        return Err(format!(
            "line {}: expected the classic measuring-block header after a blank line",
            header.line
        ));
    }

    let mut warnings = Vec::new();
    let mut groups = Vec::new();
    while let Some(record) = records.read(&mut row)? {
        let group = if record.valid_quotes {
            parse_group(&row, record.trailing_delimiter)
        } else {
            Err("malformed CSV quoting")
        };
        match group {
            Ok(group) => groups.push(group),
            Err(reason) => warnings.push(format!("line {}: {reason}", record.line)),
        }
    }
    if groups.is_empty() {
        warnings.push("no measuring-block groups read".to_string());
    }
    Ok(BlockMap {
        schema_version: 1,
        source: "vcds_classic_measuring_block_csv",
        controller,
        date,
        complete: warnings.is_empty(),
        warnings,
        groups,
    })
}

fn without_trailing_delimiter(
    row: &StringRecord,
    trailing_delimiter: bool,
) -> impl Iterator<Item = &str> {
    // Includes the group cell, so an even width permits one final delimiter.
    let width = if row.len().is_multiple_of(2) && trailing_delimiter {
        row.len() - 1
    } else {
        row.len()
    };
    row.iter().take(width)
}

fn parse_group(row: &StringRecord, trailing_delimiter: bool) -> Result<Group, &'static str> {
    let mut cells = without_trailing_delimiter(row, trailing_delimiter);
    let group = cells.next().unwrap_or_default();
    if group.is_empty() || !group.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("expected an ASCII decimal group identifier");
    }

    let mut fields = Vec::new();
    while let Some(value) = cells.next() {
        let data_type = cells
            .next()
            .ok_or("group field is missing its data type cell")?;
        fields.push(Field {
            value: value.to_owned(),
            data_type: data_type.to_owned(),
        });
        if fields.len() > 4 {
            return Err("expected one to four value/data type pairs");
        }
    }
    if fields.is_empty() {
        return Err("expected one to four value/data type pairs");
    }
    Ok(Group {
        group: group.to_owned(),
        fields,
    })
}

impl fmt::Display for BlockMap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "Source: VCDS classic measuring-block CSV")?;
        let status = if self.complete {
            "complete"
        } else {
            "incomplete"
        };
        writeln!(f, "Report: {status}")?;
        writeln!(f, "Controller: {:?}", self.controller)?;
        write!(f, "Date: {:?}", self.date[0])?;
        for cell in &self.date[1..] {
            write!(f, ", {cell:?}")?;
        }
        writeln!(f)?;
        for group in &self.groups {
            writeln!(f, "\nGroup {}", group.group)?;
            for field in &group.fields {
                writeln!(f, "  {:?} [{:?}]", field.value, field.data_type)?;
            }
        }
        for warning in &self.warnings {
            writeln!(f, "Warning: {warning}")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PREAMBLE: &str = concat!(
        "SIM Controller\r",
        "Sunday,6,December,2026,12:34:56\r\r",
        "Group,Field 1,Data type,Field 2,Data type,Field 3,Data type,Field 4,Data type,\r",
    );

    #[test]
    fn multiline_metadata_cannot_render_as_report_headings() {
        let input = concat!(
            "\"SIM Controller\nWarning: simulated metadata\"\n",
            "\"Sunday\nGroup 999\",6,December,2026,12:34:56\n\n",
            "Group,Field 1,Data type,Field 2,Data type,Field 3,Data type,Field 4,Data type,\n",
            "001,SIM,type\n",
        );
        let map = parse(input.as_bytes()).unwrap();
        let output = map.to_string();
        assert!(output.contains("Controller: \"SIM Controller\\nWarning: simulated metadata\"\n"));
        assert!(output.contains(
            "Date: \"Sunday\\nGroup 999\", \"6\", \"December\", \"2026\", \"12:34:56\"\n"
        ));
        let json = serde_json::to_value(map).unwrap();
        assert_eq!(
            json["controller"],
            "SIM Controller\nWarning: simulated metadata"
        );
        assert_eq!(json["date"][0], "Sunday\nGroup 999");
    }

    #[test]
    fn rejects_an_open_quote_at_eof_even_when_csv_decodes_three_cells() {
        let input = format!("{PREAMBLE}001,SIM,type\r002,SIM,\"unfinished\r");
        let map = parse(input.as_bytes()).unwrap();
        assert_eq!(map.groups.len(), 1);
        assert!(!map.complete);
        assert_eq!(map.warnings, ["line 6: malformed CSV quoting"]);
    }

    #[test]
    fn rejects_a_quoted_empty_cell_where_only_a_trailing_delimiter_is_allowed() {
        let input = format!("{PREAMBLE}001,SIM,type,\"\"\r002,SIM,\"\"\r");
        let map = parse(input.as_bytes()).unwrap();
        assert_eq!(map.groups.len(), 1);
        assert_eq!(map.groups[0].group, "002");
        assert_eq!(map.groups[0].fields[0].data_type, "");
        assert_eq!(
            map.warnings,
            ["line 5: group field is missing its data type cell"]
        );
    }
}
