//! Versioned, transport-independent view of an offline diagnostic report.

use std::fmt;

use serde::Serialize;

use crate::ident::Identification;
use crate::scan::{ScanReport, Target};

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    VcdsAutoScan,
    Simulation,
}

#[derive(Debug, Serialize)]
pub struct DiagnosticReport {
    pub schema_version: u8,
    pub source: Source,
    pub vin: Option<String>,
    pub license_plate: Option<String>,
    pub chassis: Option<String>,
    /// Address candidates printed on the Scan line, including continuation lines.
    pub planned_addresses: Vec<String>,
    pub complete: bool,
    pub warnings: Vec<String>,
    pub controllers: Vec<Controller>,
}

#[derive(Debug, Serialize, Default)]
pub struct Controller {
    pub address: Option<String>,
    pub name: String,
    pub gateway_status: Option<String>,
    pub request_id: Option<u32>,
    pub response_id: Option<u32>,
    pub identification: Identification,
    pub serial_number: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub saved_identification: Option<SavedIdentification>,
    pub read: ReadState,
    pub faults: FaultRead,
}

/// Identification fields printed in a saved Auto-Scan.
#[derive(Debug, Serialize, Default)]
pub struct SavedIdentification {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rod: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub subsystems: Vec<SavedSubsystem>,
}

#[derive(Debug, Serialize, Default)]
pub struct SavedSubsystem {
    /// Printed subsystem number, including any leading zeroes.
    pub number: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part_number: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hardware_number: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub component: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub serial_number: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asam_dataset: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rod: Option<String>,
}

#[derive(Debug, Serialize, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ReadState {
    #[default]
    ListedOnly,
    Responded,
    Unreachable,
    Incomplete,
}

#[derive(Debug, Serialize, Default, PartialEq, Eq)]
#[serde(tag = "state", content = "records", rename_all = "snake_case")]
pub enum FaultRead {
    #[default]
    Unknown,
    Read(Vec<Fault>),
    Partial(Vec<Fault>),
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Fault {
    pub code: String,
    pub sae_code: Option<String>,
    pub description: Option<String>,
    pub details: Vec<String>,
    pub status: Option<String>,
    pub freeze_frames: Vec<Vec<Field>>,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Field {
    pub name: String,
    pub value: String,
}

impl Controller {
    fn from_target(target: Target, read: ReadState) -> Self {
        Self {
            address: target.known.map(|m| m.address.to_owned()),
            name: target.known.map_or("Unknown module", |m| m.name).to_owned(),
            request_id: Some(target.request_id),
            response_id: Some(target.response_id),
            read,
            ..Self::default()
        }
    }
}

impl DiagnosticReport {
    pub fn from_simulation(scan: &ScanReport) -> Self {
        let mut controllers = Vec::new();
        let mut warnings = Vec::new();
        for m in &scan.modules {
            let mut c = Controller::from_target(m.target, ReadState::Responded);
            c.identification = m.ident.clone();
            if let Some(reason) = &m.incomplete {
                c.read = ReadState::Incomplete;
                warnings.push(format!("{}: {reason}", m.target));
            }
            match &m.faults {
                Ok(records) => {
                    c.faults = FaultRead::Read(
                        records
                            .iter()
                            .map(|d| Fault {
                                code: format!("{:06X}", d.number()),
                                sae_code: Some(d.sae()),
                                description: None,
                                details: vec![format!("{}-{:02X}", d.sae(), d.failure_type())],
                                status: Some(format!("0x{:02X}", d.status.0)),
                                freeze_frames: Vec::new(),
                            })
                            .collect(),
                    )
                }
                Err(reason) => warnings.push(format!("{}: {reason}", m.target)),
            }
            controllers.push(c);
        }
        for &t in &scan.silent {
            controllers.push(Controller::from_target(t, ReadState::Unreachable));
        }
        for (t, reason) in &scan.failed {
            controllers.push(Controller::from_target(*t, ReadState::Incomplete));
            warnings.push(format!("{t}: {reason}"));
        }
        for node in &scan.unsupported_nodes {
            warnings.push(format!("Unsupported gateway node 0x{node:02X}"));
        }
        if let Some(reason) = &scan.sweep_reason {
            warnings.push(format!("Gateway list unavailable: {reason}"));
        }
        Self {
            schema_version: 1,
            source: Source::Simulation,
            vin: scan.vin.clone(),
            license_plate: None,
            chassis: None,
            planned_addresses: Vec::new(),
            complete: !scan.is_unreliable() && warnings.is_empty() && scan.silent.is_empty(),
            warnings,
            controllers,
        }
    }
}

impl ReadState {
    pub(crate) fn label(&self) -> &'static str {
        match self {
            Self::ListedOnly => "gateway entry only",
            Self::Responded => "responded",
            Self::Unreachable => "unreachable",
            Self::Incomplete => "incomplete",
        }
    }
}

impl fmt::Display for Controller {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "{} {}",
            self.address.as_deref().unwrap_or("??"),
            self.name
        )?;
        if let Some(status) = &self.gateway_status {
            writeln!(f, "  Gateway: {status}")?;
        }
        writeln!(f, "  Controller: {}", self.read.label())?;
        for (field, value) in [
            ("Part number", &self.identification.part_number),
            ("Hardware", &self.identification.hardware_number),
            ("Component", &self.identification.system_name),
            ("Dataset", &self.identification.odx_name),
            ("Serial", &self.serial_number),
        ] {
            if let Some(value) = value {
                writeln!(f, "  {field}: {value}")?;
            }
        }
        if let Some(saved) = &self.saved_identification {
            for (field, value) in [
                ("Labels", &saved.label),
                ("ROD", &saved.rod),
                ("Revision", &saved.revision),
            ] {
                if let Some(value) = value {
                    writeln!(f, "  {field}: {value}")?;
                }
            }
            for subsystem in &saved.subsystems {
                writeln!(f, "  Subsystem {}", subsystem.number)?;
                for (field, value) in [
                    ("Part number", &subsystem.part_number),
                    ("Hardware", &subsystem.hardware_number),
                    ("Component", &subsystem.component),
                    ("Revision", &subsystem.revision),
                    ("Serial", &subsystem.serial_number),
                    ("ASAM Dataset", &subsystem.asam_dataset),
                    ("Labels", &subsystem.label),
                    ("ROD", &subsystem.rod),
                ] {
                    if let Some(value) = value {
                        writeln!(f, "    {field}: {value}")?;
                    }
                }
            }
        }
        let faults = match &self.faults {
            FaultRead::Unknown => {
                writeln!(f, "  Faults: unread")?;
                return Ok(());
            }
            FaultRead::Read(v) if v.is_empty() => {
                writeln!(f, "  Faults: none reported")?;
                return Ok(());
            }
            FaultRead::Read(v) => v,
            FaultRead::Partial(v) => {
                writeln!(f, "  Fault list incomplete")?;
                v
            }
        };
        for fault in faults {
            writeln!(
                f,
                "  {} {}",
                fault.code,
                fault.description.as_deref().unwrap_or("")
            )?;
            for detail in &fault.details {
                writeln!(f, "    {detail}")?;
            }
            if let Some(status) = &fault.status {
                writeln!(f, "    Status: {status}")?;
            }
            for frame in &fault.freeze_frames {
                writeln!(f, "    Freeze frame")?;
                for field in frame {
                    writeln!(f, "      {}: {}", field.name, field.value)?;
                }
            }
        }
        Ok(())
    }
}

impl DiagnosticReport {
    pub(crate) fn write_status(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let source = match self.source {
            Source::VcdsAutoScan => "VCDS Auto-Scan (saved file)",
            Source::Simulation => "AxleScribe simulation",
        };
        writeln!(f, "Source: {source}")?;
        writeln!(
            f,
            "Report: {}",
            if self.complete {
                "complete"
            } else {
                "incomplete"
            }
        )?;
        Ok(())
    }

    pub(crate) fn write_identifiers(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (label, value) in [
            ("VIN", &self.vin),
            ("License plate", &self.license_plate),
            ("Chassis", &self.chassis),
        ] {
            if let Some(value) = value {
                writeln!(f, "{label}: {value}")?;
            }
        }
        Ok(())
    }

    pub(crate) fn write_warnings(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for warning in &self.warnings {
            writeln!(f, "Warning: {warning}")?;
        }
        Ok(())
    }
}

impl fmt::Display for DiagnosticReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.write_status(f)?;
        if matches!(self.source, Source::VcdsAutoScan) {
            let listed = self
                .controllers
                .iter()
                .filter(|c| c.gateway_status.is_some())
                .count();
            let detailed = self
                .controllers
                .iter()
                .filter(|c| c.read != ReadState::ListedOnly)
                .count();
            writeln!(
                f,
                "Gateway entries: {listed}; controller sections: {detailed}"
            )?;
        }
        self.write_identifiers(f)?;
        if !self.planned_addresses.is_empty() {
            writeln!(f, "Scan list: {}", self.planned_addresses.join(" "))?;
        }
        for controller in &self.controllers {
            write!(f, "\n{controller}")?;
        }
        self.write_warnings(f)
    }
}
