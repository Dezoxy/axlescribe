//! Versioned, transport-independent view of an offline diagnostic report.

use std::fmt;

use serde::Serialize;

use crate::dtc::sae_code;
use crate::ident::Identification;
use crate::modules;
use crate::scan::{ModuleReport, ScanReport, Target};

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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub coding: Option<String>,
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
    pub coding: Option<String>,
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

/// Evidence from reading the gateway installation list.
#[derive(Debug, Serialize)]
pub struct InstallationListReport {
    pub schema_version: u8,
    #[serde(flatten)]
    pub outcome: InstallationListOutcome,
}

#[derive(Debug, Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum InstallationListOutcome {
    Available { nodes: Vec<InstallationNode> },
    Unavailable { reason: String },
}

#[derive(Debug, Serialize)]
pub struct InstallationNode {
    pub node: u8,
    pub status: InstallationNodeStatus,
    pub address: Option<&'static str>,
    pub name: Option<&'static str>,
    pub request_id: Option<u32>,
    pub response_id: Option<u32>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InstallationNodeStatus {
    Known,
    Unknown,
    Unsupported,
}

impl InstallationListReport {
    pub(crate) fn from_bitmap(result: Result<Vec<u8>, String>) -> Self {
        let outcome = match result {
            Ok(bitmap) => InstallationListOutcome::Available {
                nodes: modules::nodes_in_installation_list(&bitmap)
                    .into_iter()
                    .filter(|&node| node != 0)
                    .map(InstallationNode::from_number)
                    .collect(),
            },
            Err(reason) => InstallationListOutcome::Unavailable { reason },
        };
        Self {
            schema_version: 1,
            outcome,
        }
    }

    pub fn success(&self) -> bool {
        matches!(self.outcome, InstallationListOutcome::Available { .. })
    }
}

impl InstallationNode {
    fn from_number(node: u8) -> Self {
        let request_id = modules::request_id_for_node(node);
        let known = request_id.and_then(modules::lookup);
        let status = match (request_id, known) {
            (_, Some(_)) => InstallationNodeStatus::Known,
            (Some(_), None) => InstallationNodeStatus::Unknown,
            (None, None) => InstallationNodeStatus::Unsupported,
        };
        Self {
            node,
            status,
            address: known.map(|module| module.address),
            name: known.map(|module| module.name),
            request_id,
            response_id: request_id.map(modules::response_id),
        }
    }
}

impl fmt::Display for InstallationListReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.outcome {
            InstallationListOutcome::Available { nodes } => {
                writeln!(f, "Gateway installation list: {} entries", nodes.len())?;
                for entry in nodes {
                    write!(f, "Node 0x{:02X}: ", entry.node)?;
                    match (entry.address, entry.name, entry.request_id) {
                        (Some(address), Some(name), Some(id)) => {
                            writeln!(f, "{address} {name} (0x{id:03X})")?;
                        }
                        (_, _, Some(id)) => {
                            writeln!(f, "unknown logical address (0x{id:03X})")?;
                        }
                        _ => writeln!(f, "unsupported node")?,
                    }
                }
                Ok(())
            }
            InstallationListOutcome::Unavailable { reason } => {
                writeln!(f, "Gateway installation list unavailable: {reason}")
            }
        }
    }
}

/// Read evidence from selecting a single logical address.
#[derive(Debug, Serialize)]
pub struct SelectedModuleReport {
    pub schema_version: u8,
    pub address: String,
    pub outcome: SelectedModuleOutcome,
    pub controller: Option<Controller>,
    pub vin: Option<String>,
    pub extended_session: bool,
    pub reasons: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SelectedModuleOutcome {
    UnknownAddress,
    NoResponse,
    Failed,
    Partial,
    Complete,
}

impl SelectedModuleReport {
    pub(crate) fn unknown_address(address: String) -> Self {
        Self {
            schema_version: 1,
            address,
            outcome: SelectedModuleOutcome::UnknownAddress,
            controller: None,
            vin: None,
            extended_session: false,
            reasons: vec!["unknown logical address".into()],
        }
    }

    pub(crate) fn from_read(
        address: &str,
        target: Target,
        result: Result<Option<(ModuleReport, Option<String>)>, String>,
    ) -> Self {
        let (outcome, controller, vin, extended_session, reasons) = match result {
            Ok(Some((module, vin))) => {
                let mut controller = Controller::from_module(&module);
                let reasons: Vec<_> = module
                    .incomplete
                    .into_iter()
                    .chain(
                        module
                            .faults
                            .err()
                            .map(|reason| format!("faults: {reason}")),
                    )
                    .collect();
                let outcome = if reasons.is_empty() {
                    SelectedModuleOutcome::Complete
                } else {
                    controller.read = ReadState::Incomplete;
                    SelectedModuleOutcome::Partial
                };
                (outcome, controller, vin, module.extended_session, reasons)
            }
            Ok(None) => (
                SelectedModuleOutcome::NoResponse,
                Controller::from_target(target, ReadState::Unreachable),
                None,
                false,
                vec!["no answer to the probe".into()],
            ),
            Err(reason) => (
                SelectedModuleOutcome::Failed,
                Controller::from_target(target, ReadState::Incomplete),
                None,
                false,
                vec![reason],
            ),
        };
        Self {
            schema_version: 1,
            address: address.to_owned(),
            outcome,
            controller: Some(controller),
            vin,
            extended_session,
            reasons,
        }
    }

    pub fn success(&self) -> bool {
        matches!(self.outcome, SelectedModuleOutcome::Complete)
    }
}

impl fmt::Display for SelectedModuleReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let outcome = match self.outcome {
            SelectedModuleOutcome::UnknownAddress => "unknown address",
            SelectedModuleOutcome::NoResponse => "no response",
            SelectedModuleOutcome::Failed => "failed",
            SelectedModuleOutcome::Partial => "partial",
            SelectedModuleOutcome::Complete => "complete",
        };
        writeln!(f, "Selected module {}: {outcome}", self.address)?;
        if let Some(vin) = &self.vin {
            writeln!(f, "VIN: {vin}")?;
        }
        if self.extended_session {
            writeln!(f, "Extended diagnostic session requested")?;
        }
        if let Some(controller) = &self.controller {
            let show_all_identification = matches!(
                self.outcome,
                SelectedModuleOutcome::Partial | SelectedModuleOutcome::Complete
            );
            writeln!(f)?;
            controller.write_text(f, show_all_identification)?;
        }
        for reason in &self.reasons {
            writeln!(f, "  {reason}")?;
        }
        Ok(())
    }
}

#[derive(Debug, Serialize)]
pub struct SupportedCodesReport {
    #[serde(flatten)]
    read: SelectedModuleReport,
    supported_codes: Option<Vec<SupportedCode>>,
}

#[derive(Debug, Serialize)]
struct SupportedCode {
    code: String,
    sae_code: String,
}

impl SupportedCodesReport {
    pub(crate) fn new(read: SelectedModuleReport, supported_codes: Option<&[[u8; 3]]>) -> Self {
        let supported_codes = supported_codes.map(|codes| {
            codes
                .iter()
                .map(|&[first, second, third]| SupportedCode {
                    code: format!("{first:02X}{second:02X}{third:02X}"),
                    sae_code: sae_code(first, second),
                })
                .collect()
        });
        Self {
            read,
            supported_codes,
        }
    }

    pub fn success(&self) -> bool {
        self.supported_codes.is_some() && self.read.success()
    }
}

impl fmt::Display for SupportedCodesReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.supported_codes {
            Some(codes) => {
                writeln!(f, "Supported codes:")?;
                for code in codes {
                    writeln!(f, "  {} {}", code.code, code.sae_code)?;
                }
            }
            None => writeln!(f, "Supported codes: coverage unavailable")?,
        }
        writeln!(f, "\nReported faults:")?;
        write!(f, "{}", self.read)?;
        if self.read.controller.is_none() {
            writeln!(f, "  Faults: unread")?;
        }
        Ok(())
    }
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

    fn from_module(module: &ModuleReport) -> Self {
        let read = if module.incomplete.is_some() {
            ReadState::Incomplete
        } else {
            ReadState::Responded
        };
        let mut controller = Self::from_target(module.target, read);
        controller.identification = module.ident.clone();
        if let Ok(records) = &module.faults {
            controller.faults = FaultRead::Read(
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
            );
        }
        controller
    }
}

impl DiagnosticReport {
    pub fn from_simulation(scan: &ScanReport) -> Self {
        let mut controllers = Vec::new();
        let mut warnings = Vec::new();
        for m in &scan.modules {
            if let Some(reason) = &m.incomplete {
                warnings.push(format!("{}: {reason}", m.target));
            }
            if let Err(reason) = &m.faults {
                warnings.push(format!("{}: {reason}", m.target));
            }
            controllers.push(Controller::from_module(m));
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
        self.write_text(f, false)
    }
}

impl Controller {
    fn write_text(&self, f: &mut fmt::Formatter<'_>, show_all_identification: bool) -> fmt::Result {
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
        ] {
            if let Some(value) = value {
                writeln!(f, "  {field}: {value}")?;
            } else if show_all_identification {
                writeln!(f, "  {field}: unknown")?;
            }
        }
        if show_all_identification {
            for (field, value) in [
                ("Software version", &self.identification.software_version),
                ("Hardware version", &self.identification.hardware_version),
            ] {
                writeln!(f, "  {field}: {}", value.as_deref().unwrap_or("unknown"))?;
            }
        }
        if let Some(value) = &self.serial_number {
            writeln!(f, "  Serial: {value}")?;
        }
        if let Some(saved) = &self.saved_identification {
            for (field, value) in [
                ("Labels", &saved.label),
                ("ROD", &saved.rod),
                ("Revision", &saved.revision),
                ("Coding", &saved.coding),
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
                    ("Coding", &subsystem.coding),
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
                    if field.name.is_empty() {
                        writeln!(f, "      {}", field.value)?;
                    } else {
                        writeln!(f, "      {}: {}", field.name, field.value)?;
                    }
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
