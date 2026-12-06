//! Selected-module clearing workflow for the in-process simulator.

use std::{
    io::{self, BufRead, Write},
    path::Path,
    process::ExitCode,
};

use axlescribe::{
    clear_run::{self, Action, Run},
    sim_clear::{ClearSession, Evidence},
};

pub(crate) fn selection(raw: &str) -> Result<Vec<String>, String> {
    let mut selected = Vec::new();
    for address in raw.split(',') {
        if !matches!(address, "01" | "09") || selected.iter().any(|entry| entry == address) {
            return Err("select 01, 09, or both once each, separated by a comma".to_owned());
        }
        selected.push(address.to_owned());
    }
    Ok(selected)
}

pub(crate) async fn run(selected: Vec<String>, path: &Path) -> ExitCode {
    let (session, evidence, mut journal) = match prepare(&selected, path).await {
        Ok(prepared) => prepared,
        Err(reason) => {
            eprintln!("{reason}");
            return ExitCode::FAILURE;
        }
    };
    let result = execute(
        &session,
        &mut journal,
        &evidence,
        path,
        io::stdin().lock(),
        io::stderr().lock(),
    )
    .await;
    if let Err(reason) = &result {
        eprintln!("{reason}");
    }
    match clear_run::inspect(path) {
        Ok(report) => {
            if result.is_err() && report.success() {
                eprintln!("the simulator clear run did not confirm durable completion");
                return ExitCode::FAILURE;
            }
            if let Err(error) = writeln!(io::stdout().lock(), "{report}") {
                eprintln!("could not write simulator clear result: {error}");
                return ExitCode::FAILURE;
            }
            if result.is_ok() && report.success() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(reason) => {
            eprintln!("could not inspect the simulator clear run: {reason}");
            ExitCode::FAILURE
        }
    }
}

async fn prepare(
    selected: &[String],
    path: &Path,
) -> Result<(ClearSession, Vec<Evidence>, Run), String> {
    let session = ClearSession::start()?;
    let mut evidence = Vec::with_capacity(selected.len());
    for address in selected {
        let observation = session
            .read(address)
            .await
            .map_err(|reason| format!("SIM {address} preflight failed: {reason}"))?;
        evidence.push(observation);
    }
    let journal = Run::create(path, &evidence)?;
    Ok((session, evidence, journal))
}

trait ClearingSession {
    async fn read(&self, address: &str) -> Result<Evidence, String>;
    fn apply(&self, evidence: &Evidence) -> Result<(), String>;
}

impl ClearingSession for ClearSession {
    async fn read(&self, address: &str) -> Result<Evidence, String> {
        self.read(address).await
    }

    fn apply(&self, evidence: &Evidence) -> Result<(), String> {
        self.apply(evidence)
    }
}

async fn execute(
    session: &impl ClearingSession,
    journal: &mut Run,
    evidence: &[Evidence],
    path: &Path,
    stdin: impl BufRead,
    stderr: impl Write,
) -> Result<(), String> {
    let confirmation = match review(evidence, path, stderr) {
        Ok(confirmation) => confirmation,
        Err(error) => return journal.stop(&format!("could not display the confirmation: {error}")),
    };
    match confirm(stdin, &confirmation) {
        Ok(true) => {}
        Ok(false) => return journal.stop("confirmation cancelled or did not match"),
        Err(error) => return journal.stop(&format!("could not read confirmation: {error}")),
    }

    for before in evidence {
        match session.read(&before.address).await {
            Ok(actual) if actual == *before => {}
            Ok(_) => {
                return journal.stop(&format!(
                    "SIM {} evidence changed after review",
                    before.address
                ));
            }
            Err(reason) => {
                return journal.stop(&format!("SIM {} recheck failed: {reason}", before.address));
            }
        }
    }

    for before in evidence {
        let address = &before.address;
        journal.intent(address)?;
        if let Err(reason) = session.apply(before) {
            journal.action(address, Action::Refused)?;
            return journal.stop(&format!("SIM {address} refused the action: {reason}"));
        }
        journal.action(address, Action::Confirmed)?;
        match session.read(address).await {
            Ok(after) => {
                journal.verification(address, Some(&after))?;
                if after.address != *address
                    || after.part_number != before.part_number
                    || after.hardware_number != before.hardware_number
                    || after.mask != before.mask
                {
                    return journal.stop(&format!("SIM {address} readback evidence did not match"));
                }
                if !after.faults.is_empty() {
                    return journal.stop(&format!("SIM {address} still reports selected faults"));
                }
            }
            Err(reason) => {
                journal.verification(address, None)?;
                return journal.stop(&format!("SIM {address} readback failed: {reason}"));
            }
        }
    }
    Ok(())
}

fn review(evidence: &[Evidence], path: &Path, mut output: impl Write) -> io::Result<String> {
    writeln!(
        output,
        "SIMULATED CAR: reviewing selected fixture faults from {:?}",
        path.join("pre-clear.json")
    )?;
    let mut confirmation = String::from("SIM");
    for item in evidence {
        confirmation.push(' ');
        confirmation.push_str(&item.address);
        writeln!(
            output,
            "  {} part {:?}, hardware {:?}, fault status mask 0x{:02X}",
            item.address, item.part_number, item.hardware_number, item.mask
        )?;
        for [hi, mid, lo, status] in &item.faults {
            writeln!(
                output,
                "    fault {hi:02X}{mid:02X}{lo:02X} status 0x{status:02X}"
            )?;
        }
        if item.faults.is_empty() {
            writeln!(output, "    no reported faults")?;
        }
    }
    writeln!(output, "Type {confirmation} and press Enter to confirm.")?;
    output.flush()?;
    Ok(confirmation)
}

fn confirm(input: impl BufRead, expected: &str) -> io::Result<bool> {
    let mut line = Vec::new();
    input
        .take((expected.len() + 2) as u64)
        .read_until(b'\n', &mut line)?;
    Ok(line
        .strip_suffix(b"\r\n")
        .or_else(|| line.strip_suffix(b"\n"))
        == Some(expected.as_bytes()))
}

#[cfg(test)]
mod tests {
    use std::{
        cell::RefCell,
        collections::VecDeque,
        fs,
        path::PathBuf,
        sync::atomic::{AtomicUsize, Ordering},
    };

    use serde_json::Value;

    use super::*;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            loop {
                let path = std::env::temp_dir().join(format!(
                    "axlescribe-clear-cli-{}-{}",
                    std::process::id(),
                    NEXT.fetch_add(1, Ordering::Relaxed)
                ));
                match fs::create_dir(&path) {
                    Ok(()) => return Self(path),
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                    Err(error) => panic!("could not create test directory: {error}"),
                }
            }
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[derive(Default)]
    struct ScriptedSession {
        reads: RefCell<VecDeque<(&'static str, Result<Evidence, String>)>>,
        actions: RefCell<Vec<String>>,
        refuse: bool,
    }

    impl ClearingSession for ScriptedSession {
        async fn read(&self, address: &str) -> Result<Evidence, String> {
            let (expected, result) = self.reads.borrow_mut().pop_front().expect("scripted read");
            assert_eq!(address, expected);
            result
        }

        fn apply(&self, evidence: &Evidence) -> Result<(), String> {
            self.actions.borrow_mut().push(evidence.address.clone());
            if self.refuse {
                return Err("SIM refusal".into());
            }
            Ok(())
        }
    }

    fn snapshot() -> [Evidence; 2] {
        ["01", "09"].map(|address| Evidence {
            address: address.to_owned(),
            part_number: format!("SIM-{address}-SW"),
            hardware_number: format!("SIM-{address}-HW"),
            mask: axlescribe::scan::ScanOptions::default().dtc_status_mask,
            faults: vec![[0x01, 0x23, 0x45, 0x09]],
        })
    }

    async fn exercise(session: &ScriptedSession, input: &[u8]) -> Value {
        let scratch = Scratch::new();
        let path = scratch.0.join("run");
        let evidence = snapshot();
        let mut journal = Run::create(&path, &evidence).unwrap();
        let mut prompt = Vec::new();
        execute(session, &mut journal, &evidence, &path, input, &mut prompt)
            .await
            .unwrap();
        let prompt = String::from_utf8(prompt).unwrap();
        assert!(prompt.contains("Type SIM 01 09"));
        assert!(prompt.contains("pre-clear.json"));
        assert!(prompt.contains("fault 012345 status 0x09"));
        assert!(session.reads.borrow().is_empty());
        serde_json::to_value(clear_run::inspect(&path).unwrap()).unwrap()
    }

    #[test]
    fn selection_and_confirmation_keep_the_exact_order() {
        assert_eq!(selection("09,01").unwrap(), ["09", "01"]);
        for invalid in ["", "01,01", "01,", "01, 09", "01,15", "0001", "09,01,09"] {
            assert!(selection(invalid).is_err(), "{invalid:?}");
        }
        assert!(confirm(&b"SIM 09 01\n"[..], "SIM 09 01").unwrap());
        assert!(confirm(&b"SIM 09 01\r\n"[..], "SIM 09 01").unwrap());
        for invalid in [
            "",
            "SIM 09 01",
            "SIM 01 09\n",
            "SIM 09 01 \n",
            " SIM 09 01\n",
        ] {
            assert!(!confirm(invalid.as_bytes(), "SIM 09 01").unwrap());
        }
    }

    #[tokio::test]
    async fn cancellation_and_recheck_changes_prevent_all_actions() {
        let session = ScriptedSession::default();
        let report = exercise(&session, b"SIM 09 01\n").await;
        assert_eq!(report["complete"], false);
        assert!(session.actions.borrow().is_empty());

        let [first, mut second] = snapshot();
        second.faults.clear();
        session
            .reads
            .borrow_mut()
            .extend([("01", Ok(first)), ("09", Ok(second))]);
        let report = exercise(&session, b"SIM 01 09\n").await;
        assert_eq!(report["complete"], false);
        assert!(session.actions.borrow().is_empty());
    }

    #[tokio::test]
    async fn refusal_or_unverified_readback_leaves_later_module_unattempted() {
        let [remaining, _] = snapshot();
        let mut mismatch = remaining.clone();
        mismatch.mask ^= 1;
        mismatch.faults.clear();
        for (verification, readback) in [
            ("unknown", None),
            ("unknown", Some(Err("SIM unavailable readback".into()))),
            ("evidence_mismatch", Some(Ok(mismatch))),
            ("faults_remain", Some(Ok(remaining))),
        ] {
            let [first, second] = snapshot();
            let mut reads = VecDeque::from([("01", Ok(first)), ("09", Ok(second))]);
            let refuse = readback.is_none();
            if let Some(readback) = readback {
                reads.push_back(("01", readback));
            }
            let session = ScriptedSession {
                reads: RefCell::new(reads),
                refuse,
                ..ScriptedSession::default()
            };
            let report = exercise(&session, b"SIM 01 09\n").await;
            assert_eq!(report["complete"], false);
            assert_eq!(session.actions.borrow().as_slice(), ["01"]);
            assert_eq!(
                report["modules"][0]["action"],
                if refuse { "refused" } else { "confirmed" }
            );
            if !refuse {
                assert_eq!(report["modules"][0]["verification"], verification);
            }
            assert_eq!(report["modules"][1]["action"], "not_attempted");
        }
    }
}
