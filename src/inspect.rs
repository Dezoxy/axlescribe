//! Inspect controller observations from a saved diagnostic report.

use std::fmt;

use serde::Serialize;

use crate::report::{Controller, DiagnosticReport, FaultRead, Source};

#[derive(Serialize)]
pub struct Inspection<'a> {
    schema_version: u8,
    source: &'a Source,
    complete: bool,
    warnings: &'a [String],
    vin: Option<&'a str>,
    license_plate: Option<&'a str>,
    chassis: Option<&'a str>,
    #[serde(flatten)]
    outcome: Outcome<'a>,
    #[serde(skip)]
    report: &'a DiagnosticReport,
}

#[derive(Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
enum Outcome<'a> {
    List {
        controllers: &'a [Controller],
    },
    Observed {
        address: String,
        controller: &'a Controller,
    },
    PlannedOnly {
        address: String,
    },
    Absent {
        address: String,
    },
}

/// List observed controllers or inspect one address, matching hex digits
/// case-insensitively and preserving the distinction between two and four digits.
/// Validate externally provided addresses with [`crate::autoscan::normalize_address`].
pub fn inspect<'a>(report: &'a DiagnosticReport, address: Option<&str>) -> Inspection<'a> {
    let outcome = match address {
        None => Outcome::List {
            controllers: &report.controllers,
        },
        Some(address) => {
            let address = address.to_ascii_uppercase();
            let controller = report.controllers.iter().find(|c| {
                c.address
                    .as_deref()
                    .is_some_and(|code| code.eq_ignore_ascii_case(&address))
            });
            if let Some(controller) = controller {
                Outcome::Observed {
                    address,
                    controller,
                }
            } else if report
                .planned_addresses
                .iter()
                .any(|code| code.eq_ignore_ascii_case(&address))
            {
                Outcome::PlannedOnly { address }
            } else {
                Outcome::Absent { address }
            }
        }
    };
    Inspection {
        schema_version: 1,
        source: &report.source,
        complete: report.complete,
        warnings: &report.warnings,
        vin: report.vin.as_deref(),
        license_plate: report.license_plate.as_deref(),
        chassis: report.chassis.as_deref(),
        outcome,
        report,
    }
}

impl Inspection<'_> {
    pub fn success(&self) -> bool {
        self.complete
            && matches!(
                self.outcome,
                Outcome::List { .. } | Outcome::Observed { .. }
            )
    }
}

impl fmt::Display for Inspection<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.report.write_status(f)?;
        self.report.write_identifiers(f)?;
        match &self.outcome {
            Outcome::List { controllers } => {
                writeln!(f, "Observed controllers: {}", controllers.len())?;
                for controller in *controllers {
                    write!(
                        f,
                        "{} {} | {}",
                        controller.address.as_deref().unwrap_or("??"),
                        controller.name,
                        controller.read.label()
                    )?;
                    if let Some(status) = &controller.gateway_status {
                        write!(f, " | Gateway: {status}")?;
                    }
                    match &controller.faults {
                        FaultRead::Unknown => writeln!(f, " | Faults: unread")?,
                        FaultRead::Read(records) => writeln!(f, " | Faults: {}", records.len())?,
                        FaultRead::Partial(records) => {
                            writeln!(f, " | Faults: {} (partial)", records.len())?
                        }
                    }
                }
            }
            Outcome::Observed { controller, .. } => write!(f, "\n{controller}")?,
            Outcome::PlannedOnly { address } => {
                writeln!(f, "{address}: planned only (listed on the Scan line)")?;
            }
            Outcome::Absent { address } => writeln!(f, "{address}: absent from the saved report")?,
        }
        self.report.write_warnings(f)
    }
}
