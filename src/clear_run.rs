//! Durable evidence for an owner-local simulated clearing run.

use std::{
    fmt,
    fs::{self, DirBuilder, File, OpenOptions},
    io::{Read, Write},
    path::Path,
};

use serde::{Deserialize, Serialize};

use crate::{autoscan::MAX_BYTES, sim_clear::Evidence};

const BEFORE: &str = "pre-clear.json";
const JOURNAL: &str = "journal.jsonl";
const VERSION: u8 = 1;
const SOURCE: &str = "simulation";

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    schema_version: u8,
    source: String,
    selection: Vec<String>,
    evidence: Vec<Evidence>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Confirmed,
    Refused,
    Uncertain,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "event", rename_all = "snake_case", deny_unknown_fields)]
enum Event {
    Initialized {
        snapshot: Snapshot,
    },
    Intent {
        address: String,
    },
    Action {
        address: String,
        outcome: Action,
    },
    Verification {
        address: String,
        observation: Option<Evidence>,
    },
    Stopped {
        reason: String,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Verification {
    Unknown,
    Empty,
    FaultsRemain,
    EvidenceMismatch,
}

#[derive(Clone, Debug, Default)]
struct Module {
    intent: bool,
    outcome: Option<Action>,
    verification: Option<Verification>,
    readback: Option<Evidence>,
}

impl Module {
    fn verified(&self) -> bool {
        self.outcome == Some(Action::Confirmed) && self.verification == Some(Verification::Empty)
    }
}

#[derive(Clone, Debug)]
struct Progress {
    modules: Vec<Module>,
    stopped: Option<String>,
}

impl Progress {
    fn new(snapshot: &Snapshot) -> Self {
        Self {
            modules: vec![Module::default(); snapshot.evidence.len()],
            stopped: None,
        }
    }

    fn apply(&mut self, snapshot: &Snapshot, event: Event) -> Result<(), &'static str> {
        if self.stopped.is_some() {
            return Err("journal event after run stopped");
        }
        let Some(index) = self.modules.iter().position(|module| !module.verified()) else {
            return Err("journal event after run completed");
        };
        let module = &mut self.modules[index];
        let expected = &snapshot.evidence[index];
        match event {
            Event::Intent { address } if address == expected.address && !module.intent => {
                module.intent = true;
            }
            Event::Action { address, outcome }
                if address == expected.address && module.intent && module.outcome.is_none() =>
            {
                module.outcome = Some(outcome);
            }
            Event::Verification {
                address,
                observation,
            } if address == expected.address
                && module.outcome.is_some()
                && module.verification.is_none() =>
            {
                let verification = match &observation {
                    None => Verification::Unknown,
                    Some(seen)
                        if seen.address != expected.address
                            || seen.part_number != expected.part_number
                            || seen.hardware_number != expected.hardware_number
                            || seen.mask != expected.mask
                            || !valid_faults(seen) =>
                    {
                        Verification::EvidenceMismatch
                    }
                    Some(seen) if seen.faults.is_empty() => Verification::Empty,
                    Some(_) => Verification::FaultsRemain,
                };
                module.verification = Some(verification);
                module.readback = observation;
            }
            Event::Stopped { reason } if !reason.trim().is_empty() => self.stopped = Some(reason),
            _ => return Err("unexpected journal event or module order"),
        }
        Ok(())
    }
}

pub struct Run {
    snapshot: Snapshot,
    progress: Progress,
    journal: File,
    journal_bytes: usize,
    failed: bool,
}

impl Run {
    pub fn create(path: &Path, evidence: &[Evidence]) -> Result<Self, String> {
        let snapshot = Snapshot {
            schema_version: VERSION,
            source: SOURCE.to_owned(),
            selection: evidence
                .iter()
                .map(|module| module.address.clone())
                .collect(),
            evidence: evidence.to_vec(),
        };
        validate(&snapshot)?;
        let mut builder = DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder
            .create(path)
            .map_err(|error| format!("create run directory: {error}"))?;
        let mut pre_clear = create_file(path, BEFORE)?;
        append(&mut pre_clear, &snapshot, 0)?;
        let mut journal = create_file(path, JOURNAL)?;
        let journal_bytes = append(
            &mut journal,
            &Event::Initialized {
                snapshot: snapshot.clone(),
            },
            0,
        )?;
        sync_directory(path)?;
        let parent = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        sync_directory(parent)?;
        Ok(Self {
            progress: Progress::new(&snapshot),
            snapshot,
            journal,
            journal_bytes,
            failed: false,
        })
    }

    pub fn intent(&mut self, address: &str) -> Result<(), String> {
        self.record(Event::Intent {
            address: address.to_owned(),
        })
    }

    pub fn action(&mut self, address: &str, outcome: Action) -> Result<(), String> {
        self.record(Event::Action {
            address: address.to_owned(),
            outcome,
        })
    }

    pub fn verification(
        &mut self,
        address: &str,
        observation: Option<&Evidence>,
    ) -> Result<(), String> {
        self.record(Event::Verification {
            address: address.to_owned(),
            observation: observation.cloned(),
        })
    }

    pub fn stop(&mut self, reason: &str) -> Result<(), String> {
        self.record(Event::Stopped {
            reason: reason.to_owned(),
        })
    }

    fn record(&mut self, event: Event) -> Result<(), String> {
        if self.failed {
            return Err("journal is unavailable after a write failure".to_owned());
        }
        let mut next = self.progress.clone();
        let data = encode(&event, self.journal_bytes)?;
        next.apply(&self.snapshot, event)?;
        if let Err(error) = write_synced(&mut self.journal, &data) {
            self.failed = true;
            return match self
                .journal
                .set_len(self.journal_bytes as u64)
                .and_then(|()| self.journal.sync_all())
            {
                Ok(()) => Err(error),
                Err(rollback) => Err(format!(
                    "{error}; could not restore journal prefix: {rollback}"
                )),
            };
        }
        self.journal_bytes += data.len();
        self.progress = next;
        Ok(())
    }
}

fn validate(snapshot: &Snapshot) -> Result<(), String> {
    if snapshot.schema_version != VERSION || snapshot.source != SOURCE {
        return Err("unsupported pre-clear schema or source".to_owned());
    }
    if !(1..=2).contains(&snapshot.selection.len())
        || snapshot.selection.len() != snapshot.evidence.len()
        || (snapshot.selection.len() == 2 && snapshot.selection[0] == snapshot.selection[1])
        || snapshot
            .selection
            .iter()
            .zip(&snapshot.evidence)
            .any(|(address, evidence)| {
                !matches!(address.as_str(), "01" | "09")
                    || address != &evidence.address
                    || evidence.part_number.trim().is_empty()
                    || evidence.hardware_number.trim().is_empty()
                    || evidence.mask != crate::scan::ScanOptions::default().dtc_status_mask
                    || !valid_faults(evidence)
            })
    {
        return Err("invalid selected evidence in pre-clear report".to_owned());
    }
    Ok(())
}

fn valid_faults(evidence: &Evidence) -> bool {
    evidence.faults.is_sorted()
        && evidence
            .faults
            .iter()
            .all(|record| record[3] & evidence.mask != 0)
}

fn create_file(path: &Path, name: &str) -> Result<File, String> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options
        .open(path.join(name))
        .map_err(|error| format!("create {name}: {error}"))
}

fn sync_directory(path: &Path) -> Result<(), String> {
    File::open(path)
        .and_then(|directory| directory.sync_all())
        .map_err(|error| format!("synchronize run directory: {error}"))
}

fn encode(value: &impl Serialize, offset: usize) -> Result<Vec<u8>, String> {
    let mut bytes = serde_json::to_vec(value).map_err(|error| error.to_string())?;
    bytes.push(b'\n');
    if offset + bytes.len() > MAX_BYTES {
        return Err("run evidence exceeds 16 MiB".to_owned());
    }
    Ok(bytes)
}

fn write_synced(file: &mut File, data: &[u8]) -> Result<(), String> {
    file.write_all(data)
        .and_then(|()| file.sync_all())
        .map_err(|error| format!("persist run evidence: {error}"))
}

fn append(file: &mut File, value: &impl Serialize, offset: usize) -> Result<usize, String> {
    let data = encode(value, offset)?;
    write_synced(file, &data)?;
    Ok(data.len())
}

fn read_file(directory: &Path, name: &str) -> Result<Vec<u8>, String> {
    let path = directory.join(name);
    let load = || -> std::io::Result<Vec<u8>> {
        if !fs::symlink_metadata(&path)?.is_file() {
            return Err(std::io::Error::other("expected a regular file"));
        }
        let file = File::open(path)?;
        if !file.metadata()?.is_file() {
            return Err(std::io::Error::other("expected a regular file"));
        }
        let mut bytes = Vec::new();
        file.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes)?;
        Ok(bytes)
    };
    load().map_err(|error| format!("read {name}: {error}"))
}

#[derive(Debug, Serialize)]
pub struct RunReport {
    schema_version: u8,
    source: &'static str,
    complete: bool,
    journal_complete: bool,
    selection: Vec<String>,
    before: Vec<Evidence>,
    modules: Vec<ModuleReport>,
    stop_reason: Option<String>,
    warnings: Vec<String>,
}

#[derive(Debug, Serialize)]
struct ModuleReport {
    address: String,
    action: &'static str,
    verification: Verification,
    readback: Option<Evidence>,
    verified: bool,
}

impl RunReport {
    pub fn success(&self) -> bool {
        self.complete
    }
}

/// Read the saved snapshot and the valid journal prefix without resuming the run.
pub fn inspect(path: &Path) -> Result<RunReport, String> {
    let directory =
        fs::symlink_metadata(path).map_err(|error| format!("open run directory: {error}"))?;
    if !directory.is_dir() {
        return Err("expected a run directory".to_owned());
    }
    let bytes = read_file(path, BEFORE)?;
    if bytes.len() > MAX_BYTES {
        return Err(format!("{BEFORE} exceeds 16 MiB"));
    }
    let snapshot: Snapshot =
        serde_json::from_slice(&bytes).map_err(|_| "invalid pre-clear JSON")?;
    validate(&snapshot)?;
    let mut progress = Progress::new(&snapshot);
    let warnings = match read_file(path, JOURNAL)
        .and_then(|bytes| recover(&snapshot, &mut progress, &bytes))
    {
        Ok(()) => Vec::new(),
        Err(warning) => vec![warning],
    };
    let journal_complete = warnings.is_empty();
    let modules: Vec<_> = snapshot
        .selection
        .iter()
        .zip(progress.modules)
        .map(|(address, module)| {
            let action = match module.outcome {
                Some(Action::Confirmed) => "confirmed",
                Some(Action::Refused) => "refused",
                Some(Action::Uncertain) => "uncertain",
                None if module.intent || (!journal_complete && progress.stopped.is_none()) => {
                    "uncertain"
                }
                None => "not_attempted",
            };
            ModuleReport {
                address: address.clone(),
                action,
                verification: module.verification.unwrap_or(Verification::Unknown),
                verified: module.verified(),
                readback: module.readback,
            }
        })
        .collect();
    Ok(RunReport {
        schema_version: VERSION,
        source: SOURCE,
        complete: journal_complete && modules.iter().all(|module| module.verified),
        journal_complete,
        selection: snapshot.selection,
        before: snapshot.evidence,
        modules,
        stop_reason: progress.stopped,
        warnings,
    })
}

fn recover(snapshot: &Snapshot, progress: &mut Progress, bytes: &[u8]) -> Result<(), String> {
    if bytes.is_empty() {
        return Err("missing journal initialization".to_owned());
    }
    let bounded = &bytes[..bytes.len().min(MAX_BYTES)];
    for (index, line) in bounded.split_inclusive(|&byte| byte == b'\n').enumerate() {
        let number = index + 1;
        if !line.ends_with(b"\n") {
            if bytes.len() > MAX_BYTES {
                return Err(format!("journal line {number}: {JOURNAL} exceeds 16 MiB"));
            }
            return Err(format!("journal line {number}: incomplete record"));
        }
        let event: Event = serde_json::from_slice(line)
            .map_err(|_| format!("journal line {number}: invalid event"))?;
        if index == 0 {
            if !matches!(event, Event::Initialized { snapshot: saved } if &saved == snapshot) {
                return Err(
                    "journal line 1: initialization does not match pre-clear snapshot".to_owned(),
                );
            }
        } else {
            progress
                .apply(snapshot, event)
                .map_err(|error| format!("journal line {number}: {error}"))?;
        }
    }
    if bytes.len() > MAX_BYTES {
        return Err(format!("{JOURNAL} exceeds 16 MiB"));
    }
    Ok(())
}

impl fmt::Display for RunReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "SIM clear run")?;
        writeln!(f, "Selection: {}", self.selection.join(" "))?;
        for (before, module) in self.before.iter().zip(&self.modules) {
            writeln!(
                f,
                "SIM {}: action {}, verification {}, verified {}",
                module.address,
                module.action,
                match module.verification {
                    Verification::Unknown => "unknown",
                    Verification::Empty => "empty",
                    Verification::FaultsRemain => "faults remain",
                    Verification::EvidenceMismatch => "evidence mismatch",
                },
                if module.verified { "yes" } else { "no" },
            )?;
            writeln!(
                f,
                "  Pre-clear mask {:02X}, faults: {:02X?}",
                before.mask, before.faults
            )?;
            if let Some(readback) = &module.readback {
                writeln!(
                    f,
                    "  Readback mask {:02X}, faults: {:02X?}",
                    readback.mask, readback.faults
                )?;
            }
        }
        if let Some(reason) = &self.stop_reason {
            writeln!(f, "Stopped: {reason:?}")?;
        }
        for warning in &self.warnings {
            writeln!(f, "Warning: {warning:?}")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        path::PathBuf,
        sync::atomic::{AtomicUsize, Ordering},
    };

    struct Scratch(PathBuf);

    impl Scratch {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            loop {
                let path = std::env::temp_dir().join(format!(
                    "axlescribe-clear-run-{}-{}",
                    std::process::id(),
                    NEXT.fetch_add(1, Ordering::Relaxed),
                ));
                match fs::create_dir(&path) {
                    Ok(()) => return Self(path),
                    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                    Err(error) => panic!("create scratch directory: {error}"),
                }
            }
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn evidence(address: &str) -> Evidence {
        Evidence {
            address: address.to_owned(),
            part_number: "SIM-SW".to_owned(),
            hardware_number: "SIM-HW".to_owned(),
            mask: crate::scan::ScanOptions::default().dtc_status_mask,
            faults: vec![[0, 0, 1, 0x08]],
        }
    }

    #[test]
    fn reopens_between_intent_action_and_verified_readback() {
        let scratch = Scratch::new();
        let path = scratch.0.join("run");
        let engine = evidence("01");
        let electrics = evidence("09");
        let mut run = Run::create(&path, &[engine.clone(), electrics.clone()]).unwrap();
        assert_eq!(inspect(&path).unwrap().modules[0].action, "not_attempted");
        assert!(run.intent("09").is_err());
        run.intent("01").unwrap();
        let report = inspect(&path).unwrap();
        assert_eq!(report.modules[0].action, "uncertain");
        assert_eq!(report.modules[1].action, "not_attempted");
        assert!(!report.success());

        run.action("01", Action::Confirmed).unwrap();
        let report = inspect(&path).unwrap();
        assert_eq!(report.modules[0].action, "confirmed");
        assert_eq!(report.modules[0].verification, Verification::Unknown);

        let mut empty_engine = engine;
        empty_engine.faults.clear();
        run.verification("01", Some(&empty_engine)).unwrap();
        let report = inspect(&path).unwrap();
        assert!(report.modules[0].verified);
        assert_eq!(report.modules[1].action, "not_attempted");
        run.intent("09").unwrap();
        run.action("09", Action::Uncertain).unwrap();
        let mut empty_electrics = electrics;
        empty_electrics.faults.clear();
        run.verification("09", Some(&empty_electrics)).unwrap();
        run.stop("readback cannot resolve an uncertain action")
            .unwrap();
        let report = inspect(&path).unwrap();
        assert!(!report.success());
        assert_eq!(report.modules[1].verification, Verification::Empty);
        assert!(!report.modules[1].verified);
        assert!(run.intent("09").is_err());
    }

    #[test]
    fn a_torn_or_missing_journal_marks_unknown_actions_conservatively() {
        let scratch = Scratch::new();
        let path = scratch.0.join("run");
        let mut run = Run::create(&path, &[evidence("01"), evidence("09")]).unwrap();
        run.intent("01").unwrap();
        run.action("01", Action::Confirmed).unwrap();
        drop(run);
        OpenOptions::new()
            .append(true)
            .open(path.join(JOURNAL))
            .unwrap()
            .write_all(br#"{"event":"verification""#)
            .unwrap();

        let report = inspect(&path).unwrap();
        assert!(!report.journal_complete);
        assert!(!report.success());
        assert_eq!(report.modules[0].action, "confirmed");
        assert_eq!(report.modules[0].verification, Verification::Unknown);
        assert_eq!(report.modules[1].action, "uncertain");
        assert_eq!(report.warnings, ["journal line 4: incomplete record"]);

        fs::remove_file(path.join(JOURNAL)).unwrap();
        let report = inspect(&path).unwrap();
        assert!(!report.journal_complete);
        assert!(
            report
                .modules
                .iter()
                .all(|module| module.action == "uncertain")
        );
    }

    #[test]
    fn refuses_occupied_storage_and_latches_a_write_failure() {
        let scratch = Scratch::new();
        let path = scratch.0.join("run");
        let mut run = Run::create(&path, &[evidence("01")]).unwrap();
        let before = fs::read(path.join(BEFORE)).unwrap();
        let journal = fs::read(path.join(JOURNAL)).unwrap();
        assert!(Run::create(&path, &[evidence("09")]).is_err());
        assert_eq!(fs::read(path.join(BEFORE)).unwrap(), before);
        assert_eq!(fs::read(path.join(JOURNAL)).unwrap(), journal);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o700
            );
            for name in [BEFORE, JOURNAL] {
                assert_eq!(
                    fs::metadata(path.join(name)).unwrap().permissions().mode() & 0o777,
                    0o600
                );
            }
        }

        run.journal = File::open(path.join(JOURNAL)).unwrap();
        assert!(run.intent("01").is_err());
        run.journal = OpenOptions::new()
            .append(true)
            .open(path.join(JOURNAL))
            .unwrap();
        assert!(run.intent("01").is_err());
        assert_eq!(fs::read(path.join(JOURNAL)).unwrap(), journal);
    }

    #[test]
    fn verification_requires_matching_identity_and_mask() {
        let scratch = Scratch::new();
        let before = evidence("01");
        let mut readback = before.clone();
        readback.faults.clear();

        for (name, observation, expected) in [
            ("matched", readback.clone(), Verification::Empty),
            (
                "mask",
                Evidence {
                    mask: 1,
                    ..readback.clone()
                },
                Verification::EvidenceMismatch,
            ),
            (
                "identity",
                Evidence {
                    hardware_number: "SIM-DIFFERENT".to_owned(),
                    ..readback
                },
                Verification::EvidenceMismatch,
            ),
        ] {
            let path = scratch.0.join(name);
            let mut run = Run::create(&path, std::slice::from_ref(&before)).unwrap();
            run.intent("01").unwrap();
            run.action("01", Action::Confirmed).unwrap();
            run.verification("01", Some(&observation)).unwrap();
            let report = inspect(&path).unwrap();
            assert_eq!(report.modules[0].verification, expected);
            assert_eq!(report.modules[0].readback, Some(observation));
            assert_eq!(report.success(), expected == Verification::Empty);
        }
    }
}
