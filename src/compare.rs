//! Compare two imported Auto-Scans in the caller's before/after order.

use crate::report::{
    Controller, DiagnosticReport, Fault, FaultRead, ReadState, SavedSubsystem, Source,
};
use serde::Serialize;
use std::{collections::BTreeMap, fmt};

#[derive(Serialize)]
pub struct Comparison<'a> {
    pub schema_version: u8,
    pub complete: bool,
    pub before_vin: Option<&'a str>,
    pub after_vin: Option<&'a str>,
    pub warnings: Vec<String>,
    pub controllers: Vec<ControllerComparison<'a>>,
}

#[derive(Serialize)]
pub struct ControllerComparison<'a> {
    pub address: &'a str,
    pub before: Option<Observation<'a>>,
    pub after: Option<Observation<'a>>,
    pub read_state_changed: Option<bool>,
    pub gateway_status_changed: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub coding_change: Option<CodingChange<'a>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub subsystem_coding_changes: Vec<SubsystemCodingChange<'a>>,
    pub faults: FaultComparison<'a>,
}

#[derive(Serialize)]
pub struct CodingChange<'a> {
    pub before: &'a str,
    pub after: &'a str,
}

#[derive(Serialize)]
pub struct SubsystemCodingChange<'a> {
    pub number: &'a str,
    pub before: &'a str,
    pub after: &'a str,
}

#[derive(Serialize)]
pub struct Observation<'a> {
    pub name: &'a str,
    pub read: &'a ReadState,
    pub gateway_status: Option<&'a str>,
    pub part_number: Option<&'a str>,
    pub hardware_number: Option<&'a str>,
    pub serial_number: Option<&'a str>,
    pub fault_read: &'static str,
    pub reported_fault_count: Option<usize>,
}

impl<'a> From<&'a Controller> for Observation<'a> {
    fn from(c: &'a Controller) -> Self {
        Self {
            name: &c.name,
            read: &c.read,
            gateway_status: c.gateway_status.as_deref(),
            part_number: c.identification.part_number.as_deref(),
            hardware_number: c.identification.hardware_number.as_deref(),
            serial_number: c.serial_number.as_deref(),
            reported_fault_count: match &c.faults {
                FaultRead::Read(v) | FaultRead::Partial(v) => Some(v.len()),
                FaultRead::Unknown => None,
            },
            fault_read: match c.faults {
                FaultRead::Read(_) => "read",
                FaultRead::Partial(_) => "partial",
                FaultRead::Unknown => "unknown",
            },
        }
    }
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FaultComparison<'a> {
    Compared {
        codes: Vec<CodeComparison<'a>>,
    },
    IdentityChanged {
        before: Vec<FaultObservation<'a>>,
        after: Vec<FaultObservation<'a>>,
    },
}

#[derive(Serialize)]
pub struct FaultObservation<'a> {
    pub code: &'a str,
    pub description: Option<&'a str>,
    pub status: Option<&'a str>,
}

impl<'a> From<&'a Fault> for FaultObservation<'a> {
    fn from(f: &'a Fault) -> Self {
        Self {
            code: &f.code,
            description: f.description.as_deref(),
            status: f.status.as_deref(),
        }
    }
}

#[derive(Serialize)]
pub struct CodeComparison<'a> {
    pub code: &'a str,
    pub outcome: Outcome,
    pub before: Vec<FaultObservation<'a>>,
    pub after: Vec<FaultObservation<'a>>,
    /// None when statuses are missing or repeated observations cannot be paired.
    pub status_changed: Option<bool>,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    New,
    StillReported,
    NoLongerReported,
    UnknownBefore,
    UnknownAfter,
}

fn known(v: Option<&str>) -> Option<&str> {
    v.map(str::trim).filter(|s| {
        s.bytes().any(|b| b.is_ascii_alphanumeric() && b != b'0')
            && !["N/A", "UNKNOWN", "NONE"]
                .iter()
                .any(|p| s.eq_ignore_ascii_case(p))
    })
}

fn differs(a: Option<&str>, b: Option<&str>) -> bool {
    known(a)
        .zip(known(b))
        .is_some_and(|(x, y)| !x.eq_ignore_ascii_case(y))
}

fn printed_coding(value: Option<&str>) -> Option<&str> {
    value.filter(|value| {
        value.bytes().any(|b| b.is_ascii_alphanumeric())
            && !["N/A", "UNKNOWN", "NONE"]
                .iter()
                .any(|placeholder| value.eq_ignore_ascii_case(placeholder))
    })
}

fn controller_coding(controller: &Controller) -> Option<&str> {
    printed_coding(controller.saved_identification.as_ref()?.coding.as_deref())
}

fn subsystems(controller: &Controller) -> &[SavedSubsystem] {
    controller
        .saved_identification
        .as_ref()
        .map_or(&[], |saved| saved.subsystems.as_slice())
}

fn unique_subsystems(subsystems: &[SavedSubsystem]) -> BTreeMap<&str, Option<&SavedSubsystem>> {
    // Keep repeated numbers in the index as ambiguous, even if only one has coding.
    let mut by_number = BTreeMap::new();
    for subsystem in subsystems {
        by_number
            .entry(subsystem.number.as_str())
            .and_modify(|entry| *entry = None)
            .or_insert(Some(subsystem));
    }
    by_number
}

fn same_subsystem(before: &SavedSubsystem, after: &SavedSubsystem) -> bool {
    let mut matched = false;
    for (a, b) in [
        (&before.part_number, &after.part_number),
        (&before.hardware_number, &after.hardware_number),
        (&before.serial_number, &after.serial_number),
    ] {
        if let Some((a, b)) = known(a.as_deref()).zip(known(b.as_deref())) {
            if !a.eq_ignore_ascii_case(b) {
                return false;
            }
            matched = true;
        }
    }
    matched
}

fn compare_subsystem_coding<'a>(
    before: &'a Controller,
    after: &'a Controller,
) -> Vec<SubsystemCodingChange<'a>> {
    let before = subsystems(before);
    let after = subsystems(after);
    if before.is_empty() || after.is_empty() {
        return Vec::new();
    }
    let before_by_number = unique_subsystems(before);
    let after_by_number = unique_subsystems(after);
    before
        .iter()
        .filter_map(|old| {
            let number = old.number.as_str();
            if !matches!(before_by_number.get(number), Some(Some(_))) {
                return None;
            }
            let new = after_by_number.get(number).copied().flatten()?;
            if !same_subsystem(old, new) {
                return None;
            }
            let before = printed_coding(old.coding.as_deref())?;
            let after = printed_coding(new.coding.as_deref())?;
            (before != after).then_some(SubsystemCodingChange {
                number,
                before,
                after,
            })
        })
        .collect()
}

fn records(controller: Option<&Controller>) -> &[Fault] {
    match controller.map(|c| &c.faults) {
        Some(FaultRead::Read(v) | FaultRead::Partial(v)) => v,
        _ => &[],
    }
}

fn fully_read(controller: Option<&Controller>) -> bool {
    matches!(controller.map(|c| &c.faults), Some(FaultRead::Read(_)))
}

fn compare_controller<'a>(
    address: &'a str,
    before: Option<&'a Controller>,
    after: Option<&'a Controller>,
) -> ControllerComparison<'a> {
    let old = before.map(Observation::from);
    let new = after.map(Observation::from);
    let identity_changed = old.as_ref().zip(new.as_ref()).is_some_and(|(a, b)| {
        differs(a.part_number, b.part_number)
            || differs(a.hardware_number, b.hardware_number)
            || differs(a.serial_number, b.serial_number)
    });
    let compatible = before.zip(after).filter(|_| !identity_changed);
    let coding_change = compatible
        .and_then(|(a, b)| controller_coding(a).zip(controller_coding(b)))
        .filter(|(a, b)| a != b)
        .map(|(before, after)| CodingChange { before, after });
    let subsystem_coding_changes =
        compatible.map_or_else(Vec::new, |(a, b)| compare_subsystem_coding(a, b));
    let faults = if identity_changed {
        FaultComparison::IdentityChanged {
            before: records(before).iter().map(Into::into).collect(),
            after: records(after).iter().map(Into::into).collect(),
        }
    } else {
        let mut groups = BTreeMap::<&str, (Vec<FaultObservation>, Vec<FaultObservation>)>::new();
        for f in records(before) {
            groups.entry(&f.code).or_default().0.push(f.into());
        }
        for f in records(after) {
            groups.entry(&f.code).or_default().1.push(f.into());
        }
        let codes = groups
            .into_iter()
            .map(|(code, (a, b))| {
                let outcome = match (a.is_empty(), b.is_empty()) {
                    (true, _) if fully_read(before) => Outcome::New,
                    (true, _) => Outcome::UnknownBefore,
                    (_, true) if fully_read(after) => Outcome::NoLongerReported,
                    (_, true) => Outcome::UnknownAfter,
                    _ => Outcome::StillReported,
                };
                let status_changed = match (&a[..], &b[..]) {
                    ([x], [y]) => x.status.zip(y.status).map(|(s, t)| s != t),
                    _ => None,
                };
                CodeComparison {
                    code,
                    outcome,
                    status_changed,
                    before: a,
                    after: b,
                }
            })
            .collect();
        FaultComparison::Compared { codes }
    };
    let sides = old.as_ref().zip(new.as_ref());
    let read_state_changed = sides.map(|(a, b)| a.read != b.read);
    let gateway_status_changed = sides
        .and_then(|(a, b)| a.gateway_status.zip(b.gateway_status))
        .map(|(a, b)| a != b);
    ControllerComparison {
        read_state_changed,
        gateway_status_changed,
        coding_change,
        subsystem_coding_changes,
        address,
        before: old,
        after: new,
        faults,
    }
}

/// Only imported text reports share the address and printed DTC conventions used here.
pub fn compare<'a>(
    before: &'a DiagnosticReport,
    after: &'a DiagnosticReport,
) -> Result<Comparison<'a>, &'static str> {
    if !matches!(
        (&before.source, &after.source),
        (Source::VcdsAutoScan, Source::VcdsAutoScan)
    ) {
        return Err("comparison requires two saved Auto-Scans");
    }
    let before_vin = known(before.vin.as_deref());
    let after_vin = known(after.vin.as_deref());
    if differs(before_vin, after_vin) {
        return Err("the scans report different VINs");
    }
    let mut warnings = Vec::new();
    if before_vin.is_none() || after_vin.is_none() {
        warnings.push("Vehicle identity unconfirmed because a VIN is missing".into());
    }
    let mut addresses = BTreeMap::<&str, (Option<&Controller>, Option<&Controller>)>::new();
    for (side, report) in [("before", before), ("after", after)] {
        warnings.extend(report.warnings.iter().map(|w| format!("{side}: {w}")));
        for c in &report.controllers {
            let address = c
                .address
                .as_deref()
                .ok_or("missing logical controller address")?;
            let pair = addresses.entry(address).or_default();
            let slot = if side == "before" {
                &mut pair.0
            } else {
                &mut pair.1
            };
            if slot.replace(c).is_some() {
                return Err("duplicate logical controller address");
            }
        }
    }
    Ok(Comparison {
        schema_version: 1,
        complete: before.complete && after.complete,
        before_vin,
        after_vin,
        warnings,
        controllers: addresses
            .into_iter()
            .map(|(address, (a, b))| compare_controller(address, a, b))
            .collect(),
    })
}

fn write_side(
    f: &mut fmt::Formatter<'_>,
    side: &str,
    observation: Option<&Observation>,
    show_ids: bool,
) -> fmt::Result {
    let Some(c) = observation else {
        return writeln!(f, "  {side}: absent from report");
    };
    let read = match c.read {
        ReadState::Responded => "responded",
        ReadState::Unreachable => "unreachable",
        ReadState::ListedOnly => "gateway entry only",
        ReadState::Incomplete => "incomplete",
    };
    write!(
        f,
        "  {side}: {read}, gateway {}, fault list {}",
        c.gateway_status.unwrap_or("unreported"),
        c.fault_read
    )?;
    if let Some(count) = c.reported_fault_count {
        write!(f, " ({count} reported)")?;
    }
    writeln!(f)?;
    if show_ids {
        writeln!(
            f,
            "    Part {}, hardware {}, serial {}",
            c.part_number.unwrap_or("?"),
            c.hardware_number.unwrap_or("?"),
            c.serial_number.unwrap_or("?")
        )?;
    }
    Ok(())
}

fn write_fault(f: &mut fmt::Formatter<'_>, side: &str, fault: &FaultObservation) -> fmt::Result {
    writeln!(
        f,
        "    {side}: {} {} (status {})",
        fault.code,
        fault.description.unwrap_or(""),
        fault.status.unwrap_or("unreported")
    )
}

impl fmt::Display for Comparison<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "Scan comparison: {}",
            if self.complete { "complete" } else { "partial" }
        )?;
        writeln!(
            f,
            "VIN before: {} / after: {}",
            self.before_vin.unwrap_or("unknown"),
            self.after_vin.unwrap_or("unknown")
        )?;
        for w in &self.warnings {
            writeln!(f, "Warning: {w}")?;
        }
        for c in &self.controllers {
            let label = c
                .after
                .as_ref()
                .or(c.before.as_ref())
                .map_or("", |o| o.name);
            writeln!(f, "\n{} {label}", c.address)?;
            let changed = matches!(c.faults, FaultComparison::IdentityChanged { .. });
            write_side(f, "Before", c.before.as_ref(), changed)?;
            write_side(f, "After", c.after.as_ref(), changed)?;
            if c.read_state_changed == Some(true) {
                writeln!(f, "  Controller read state changed")?;
            }
            if c.gateway_status_changed == Some(true) {
                writeln!(f, "  Gateway status changed")?;
            }
            if let Some(change) = &c.coding_change {
                writeln!(
                    f,
                    "  Coding changed: {} (before), {} (after)",
                    change.before, change.after
                )?;
            }
            for change in &c.subsystem_coding_changes {
                writeln!(
                    f,
                    "  Subsystem {} coding changed: {} (before), {} (after)",
                    change.number, change.before, change.after
                )?;
            }
            match &c.faults {
                FaultComparison::IdentityChanged { before, after } => {
                    writeln!(
                        f,
                        "  Controller identity changed. Fault observations are separate."
                    )?;
                    for fault in before {
                        write_fault(f, "Before", fault)?;
                    }
                    for fault in after {
                        write_fault(f, "After", fault)?;
                    }
                }
                FaultComparison::Compared { codes } => {
                    for code in codes {
                        let outcome = match code.outcome {
                            Outcome::New => "new",
                            Outcome::StillReported => "still reported",
                            Outcome::NoLongerReported => "no longer reported",
                            Outcome::UnknownBefore => "unknown before",
                            Outcome::UnknownAfter => "unknown after",
                        };
                        writeln!(
                            f,
                            "  {}: {outcome}{}",
                            code.code,
                            if code.status_changed == Some(true) {
                                " (status changed)"
                            } else {
                                ""
                            }
                        )?;
                        for fault in &code.before {
                            write_fault(f, "Before", fault)?;
                        }
                        for fault in &code.after {
                            write_fault(f, "After", fault)?;
                        }
                    }
                }
            }
        }
        Ok(())
    }
}
