//! Offline inspection of saved Standard optical bus diagnostic reports.

use std::fmt::{self, Write};

use serde::Serialize;

const TITLE: &str = "Optical Bus Diagnostic";
const MODE: &str = "Standard";

#[derive(Debug, Serialize)]
pub struct OpticalReport {
    schema_version: u8,
    source: &'static str,
    pub complete: bool,
    mode: &'static str,
    controller_part_number: Option<String>,
    component_version: Option<String>,
    warnings: Vec<String>,
    rows: Vec<OpticalRow>,
}

#[derive(Debug, Serialize)]
struct OpticalRow {
    controller: String,
    electrical: String,
    optical: String,
}

/// Read printed diagnostic outcomes from a saved Standard report.
pub fn parse(bytes: &[u8]) -> Result<OpticalReport, String> {
    let text = crate::autoscan::decode(bytes)?;
    let mut lines = text
        .lines()
        .enumerate()
        .map(|(i, line)| (i + 1, line.trim()));
    let mut controller_part_number = None;
    let mut component_version = None;
    let mut title_found = false;

    for (number, line) in lines.by_ref() {
        let Some((label, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        match label.trim_end() {
            "Control Module Part Number" => controller_part_number = optional_text(value),
            "Component and/or Version" => component_version = optional_text(value),
            TITLE => {
                if value != MODE {
                    return Err(format!("line {number}: expected Standard optical bus mode"));
                }
                title_found = true;
                break;
            }
            _ => {}
        }
    }

    if !title_found {
        return Err("expected a Standard optical bus diagnostic report".to_owned());
    }
    let Some((header_number, header)) = lines.find(|(_, line)| !line.is_empty()) else {
        return Err("expected Controller, Electrical and Optical column headings".to_owned());
    };
    if !is_header(header) {
        return Err(format!(
            "line {header_number}: expected Controller, Electrical and Optical column headings"
        ));
    }

    let mut rows = Vec::new();
    let mut warnings = Vec::new();
    let mut footer_found = false;
    for (number, line) in lines {
        if line.is_empty() || is_separator(line, '-') {
            continue;
        }
        if is_separator(line, '*') {
            footer_found = true;
            continue;
        }
        if is_header(line)
            || line
                .split_once(':')
                .is_some_and(|(label, _)| label.trim() == TITLE)
        {
            warnings.push(format!(
                "line {number}: additional optical diagnostic report"
            ));
            break;
        }
        if footer_found {
            continue;
        }
        match parse_row(line) {
            Some(row) => rows.push(row),
            None => warnings.push(format!(
                "line {number}: expected controller, electrical and optical cells"
            )),
        }
    }
    if rows.is_empty() {
        warnings.push("no optical bus diagnostic rows".to_owned());
    }
    Ok(OpticalReport {
        schema_version: 1,
        source: "vcds_optical_bus_report",
        complete: warnings.is_empty(),
        mode: MODE,
        controller_part_number,
        component_version,
        warnings,
        rows,
    })
}

fn is_header(line: &str) -> bool {
    line.split_whitespace()
        .eq(["Controller", "Electrical", "Optical"])
}

fn parse_row(line: &str) -> Option<OpticalRow> {
    // The exported text pads with spaces or tabs, and cell positions can vary.
    let mut columns = line
        .split("  ")
        .flat_map(|part| part.split('\t'))
        .map(str::trim)
        .filter(|cell| !cell.is_empty());
    let controller = columns.next()?.to_owned();
    let electrical = columns.next()?.to_owned();
    let optical = columns.next()?.to_owned();
    if columns.next().is_some() {
        return None;
    }
    Some(OpticalRow {
        controller,
        electrical,
        optical,
    })
}

fn optional_text(value: &str) -> Option<String> {
    (!value.is_empty()).then(|| value.to_owned())
}

fn is_separator(line: &str, ch: char) -> bool {
    line.len() >= 3 && line.chars().all(|c| c == ch)
}

struct TextCell<'a>(&'a str);

impl fmt::Display for TextCell<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for ch in self.0.chars() {
            if ch.is_control()
                || matches!(
                    ch,
                    '\u{061c}' | '\u{200e}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
                        | '\u{2066}'..='\u{2069}'
                )
            {
                write!(f, "{}", ch.escape_debug())?;
            } else {
                f.write_char(ch)?;
            }
        }
        Ok(())
    }
}

impl fmt::Display for OpticalReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "Source: VCDS optical bus diagnostic report")?;
        writeln!(f, "Mode: {}", self.mode)?;
        let status = if self.complete {
            "complete"
        } else {
            "incomplete"
        };
        writeln!(f, "Report: {status}")?;
        if let Some(part_number) = &self.controller_part_number {
            writeln!(f, "Control Module Part Number: {}", TextCell(part_number))?;
        }
        if let Some(component) = &self.component_version {
            writeln!(f, "Component and/or Version: {}", TextCell(component))?;
        }
        writeln!(f, "\nController | Electrical | Optical")?;
        for row in &self.rows {
            writeln!(
                f,
                "{} | {} | {}",
                TextCell(&row.controller),
                TextCell(&row.electrical),
                TextCell(&row.optical)
            )?;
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

    const FIRST: &str = "Optical Bus Diagnostic : Standard\n\
                        Controller  Electrical  Optical\n\
                        SIM first  OK  OK\n\
                        ********\n";

    #[test]
    fn flags_additional_tables_after_a_normal_footer() {
        let first = parse(FIRST.as_bytes()).unwrap();
        assert!(first.complete);
        for next in [
            "Optical Bus Diagnostic : Standard",
            "Optical Bus Diagnostic : 3dB Attenuation",
            "Controller  Electrical  Optical",
        ] {
            let input = format!("{FIRST}\n{next}\nSIM second  ERROR  ERROR\n");
            let report = parse(input.as_bytes()).unwrap();
            assert!(!report.complete);
            assert_eq!(report.rows.len(), 1);
            assert_eq!(report.rows[0].controller, "SIM first");
            assert_eq!(
                report.warnings,
                ["line 6: additional optical diagnostic report"]
            );
        }
    }

    #[test]
    fn renders_untrusted_text_as_one_readable_line_per_value() {
        let input = "Control Module Part Number: SIM\rpart\n\
                     Component and/or Version: SIM\tversion\n\
                     Optical Bus Diagnostic : Standard\n\
                     Controller  Electrical  Optical\n\
                     SIM Módulo\u{202e}A  OK\rSTATE  OK\n";
        let report = parse(input.as_bytes()).unwrap();
        assert_eq!(report.rows[0].controller, "SIM Módulo\u{202e}A");
        let text = report.to_string();
        assert!(text.contains(r"Control Module Part Number: SIM\rpart"));
        assert!(text.contains(r"Component and/or Version: SIM\tversion"));
        assert!(text.contains(r"SIM Módulo\u{202e}A | OK\rSTATE | OK"));
        assert!(!text.contains(['\r', '\t', '\u{202e}']));
    }
}
