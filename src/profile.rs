//! Offline inspection of literal VCDS scan-profile entries.

use std::fmt;

use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct ProfileInspection {
    schema_version: u8,
    source: &'static str,
    selector: String,
    outcome: Outcome,
    complete: bool,
    warnings: Vec<String>,
    matches: Vec<Profile>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
enum Outcome {
    Found,
    NotFound,
}

#[derive(Debug, Serialize)]
struct Profile {
    line: usize,
    code: String,
    description: String,
    entries: Vec<String>,
}

impl ProfileInspection {
    pub fn success(&self) -> bool {
        self.complete && matches!(self.outcome, Outcome::Found)
    }
}

/// Normalize a chassis code for case-insensitive lookup.
pub fn normalize_selector(selector: &str) -> Option<String> {
    is_profile_code(selector).then(|| selector.to_ascii_uppercase())
}

fn is_profile_code(code: &str) -> bool {
    !code.is_empty() && code.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

/// Inspect saved profile definitions without consulting a vehicle or catalog.
pub fn inspect(bytes: &[u8], selector: &str) -> Result<ProfileInspection, String> {
    let selector =
        normalize_selector(selector).ok_or("expected an ASCII alphanumeric profile code")?;
    let text = crate::autoscan::decode(bytes)?;
    // Split both Windows and old Mac files without counting CRLF twice.
    let lines = text
        .split('\n')
        .flat_map(|line| line.strip_suffix('\r').unwrap_or(line).split('\r'));

    let mut warnings = Vec::new();
    let mut matches = Vec::new();
    let mut valid_row = false;

    for (index, line) in lines.enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with(';') {
            continue;
        }
        let number = index + 1;
        match parse_row(line) {
            Ok((code, description, entries)) => {
                valid_row = true;
                if code.eq_ignore_ascii_case(&selector) {
                    matches.push(Profile {
                        line: number,
                        code: code.to_owned(),
                        description: description.to_owned(),
                        entries: entries.map(str::to_owned).collect(),
                    });
                }
            }
            Err(reason) => warnings.push(format!("line {number}: {reason}")),
        }
    }

    if !valid_row && !warnings.is_empty() {
        return Err("expected VCDS scan profile rows".to_owned());
    }
    let outcome = if matches.is_empty() {
        Outcome::NotFound
    } else {
        Outcome::Found
    };
    Ok(ProfileInspection {
        schema_version: 1,
        source: "vcds_scan_profiles",
        selector,
        outcome,
        complete: warnings.is_empty(),
        warnings,
        matches,
    })
}

fn parse_row(line: &str) -> Result<(&str, &str, impl Iterator<Item = &str>), &'static str> {
    let mut cells = line.split(',').map(str::trim);
    let code = cells
        .next()
        .filter(|code| is_profile_code(code))
        .ok_or("expected an ASCII alphanumeric profile code")?;
    let description = cells
        .next()
        .filter(|description| !description.is_empty())
        .ok_or("expected a profile description")?;
    let mut entries = cells.peekable();
    if entries.peek().is_none()
        || !entries
            .clone()
            .all(|entry| entry.len() == 2 && entry.bytes().all(|byte| byte.is_ascii_hexdigit()))
    {
        return Err("expected one or more two-digit hexadecimal profile entries");
    }
    Ok((code, description, entries))
}

impl fmt::Display for ProfileInspection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "Source: VCDS scan profiles")?;
        writeln!(f, "Selector: {}", self.selector)?;
        let outcome = match self.outcome {
            Outcome::Found => "found",
            Outcome::NotFound => "not found",
        };
        writeln!(f, "Outcome: {outcome}")?;
        let status = if self.complete {
            "complete"
        } else {
            "incomplete"
        };
        writeln!(f, "Report: {status}")?;
        for profile in &self.matches {
            writeln!(
                f,
                "\nProfile {} (line {}): {:?}",
                profile.code, profile.line, profile.description
            )?;
            writeln!(f, "  Profile entries: {}", profile.entries.join(", "))?;
        }
        for warning in &self.warnings {
            writeln!(f, "Warning: {warning}")?;
        }
        Ok(())
    }
}
