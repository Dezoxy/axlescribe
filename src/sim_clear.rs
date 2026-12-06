//! A single virtual car session with guarded reads and in-memory fault removal.

use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

use automotive::can::AsyncCanAdapter;
use serde::{Deserialize, Serialize};
use tokio::sync::Semaphore;

use crate::{
    guard::ReadOnly,
    ident, modules,
    scan::{ScanOptions, Target, scan_module},
    sim::{self, SimCar, SimEcu},
    vbus,
};

pub(crate) use crate::scan::DEFAULT_DTC_STATUS_MASK as MASK;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Evidence {
    pub address: String,
    pub part_number: String,
    pub hardware_number: String,
    pub mask: u8,
    pub faults: Vec<[u8; 4]>,
}

struct Module {
    ecu: Arc<Mutex<SimEcu>>,
    request_id: u32,
    part_number: String,
    hardware_number: String,
}

pub struct ClearSession {
    bus: AsyncCanAdapter,
    _car: SimCar,
    modules: BTreeMap<&'static str, Module>,
    operation: Semaphore,
    options: ScanOptions,
}

impl ClearSession {
    pub fn start() -> Result<Self, String> {
        tokio::runtime::Handle::try_current().map_err(|error| error.to_string())?;
        let (tester, car_end) = vbus::pair();
        let mut modules = BTreeMap::new();
        let mut ecus = Vec::new();
        for ecu in sim::demo_car() {
            let request_id = ecu.request_id;
            let (part_number, hardware_number) = fixture_identity(&ecu);
            let ecu = Arc::new(Mutex::new(ecu));
            if let Some(address @ ("01" | "09")) = modules::lookup(request_id).map(|m| m.address) {
                if part_number.is_empty() || hardware_number.is_empty() {
                    return Err(format!("SIM {address}: incomplete fixture identity"));
                }
                modules.insert(
                    address,
                    Module {
                        ecu: Arc::clone(&ecu),
                        request_id,
                        part_number,
                        hardware_number,
                    },
                );
            }
            ecus.push(ecu);
        }
        let car = SimCar::start_shared(car_end, ecus).map_err(|error| error.to_string())?;
        Ok(Self {
            _car: car,
            modules,
            bus: AsyncCanAdapter::new(ReadOnly::new(tester, false)),
            operation: Semaphore::new(1),
            options: ScanOptions::default(),
        })
    }

    /// Read the selected controller through the same guarded bus for the whole session.
    pub async fn read(&self, address: &str) -> Result<Evidence, String> {
        let module = self.module(address)?;
        let _operation = self
            .operation
            .try_acquire()
            .map_err(|_| "SIM session is busy")?;
        let (report, _) = scan_module(&self.bus, Target::new(module.request_id), &self.options)
            .await
            .map_err(|error| error.to_string())?
            .ok_or("SIM controller did not respond")?;
        if let Some(reason) = report.incomplete {
            return Err(reason);
        }
        let (Some(part_number), Some(hardware_number)) =
            (report.ident.part_number, report.ident.hardware_number)
        else {
            return Err("SIM controller returned incomplete identity".into());
        };
        if part_number != module.part_number || hardware_number != module.hardware_number {
            return Err("SIM controller identity differs from its fixture".into());
        }
        let mut faults: Vec<_> = report
            .faults?
            .into_iter()
            .map(|record| {
                let [a, b, c] = record.code;
                [a, b, c, record.status.0]
            })
            .collect();
        faults.sort_unstable();
        Ok(Evidence {
            address: address.to_owned(),
            part_number,
            hardware_number,
            mask: MASK,
            faults,
        })
    }

    /// Recheck the confirmed observation and remove only its visible faults.
    pub fn apply(&self, evidence: &Evidence) -> Result<(), String> {
        let module = self.module(&evidence.address)?;
        let _operation = self
            .operation
            .try_acquire()
            .map_err(|_| "SIM session is busy")?;
        let mask = MASK;
        if evidence.mask != mask {
            return Err("SIM fault mask differs from the session mask".into());
        }
        let mut ecu = module
            .ecu
            .lock()
            .map_err(|_| "SIM controller state unavailable")?;
        let (part_number, hardware_number) = fixture_identity(&ecu);
        if ecu.request_id != module.request_id
            || part_number != module.part_number
            || hardware_number != module.hardware_number
            || evidence.part_number != part_number
            || evidence.hardware_number != hardware_number
        {
            return Err("SIM controller identity no longer matches the confirmed fixture".into());
        }

        let mut visible: Vec<_> = ecu
            .dtcs
            .iter()
            .copied()
            .filter(|record| record[3] & mask != 0)
            .collect();
        visible.sort_unstable();
        if visible != evidence.faults {
            return Err("SIM visible faults no longer match the confirmed records".into());
        }

        ecu.dtcs.retain(|record| record[3] & mask == 0);
        Ok(())
    }

    fn module(&self, address: &str) -> Result<&Module, String> {
        self.modules
            .get(address)
            .ok_or_else(|| format!("SIM controller {address} is outside the clearing scope"))
    }
}

fn fixture_identity(ecu: &SimEcu) -> (String, String) {
    let identity = |did| {
        ecu.dids
            .iter()
            .find(|(id, _)| *id == did)
            .map_or_else(String::new, |(_, bytes)| ident::decode_text(bytes))
    };
    (
        identity(ident::PART_NUMBER),
        identity(ident::HARDWARE_NUMBER),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn only_confirmed_visible_faults_are_removed() {
        let session = ClearSession::start().unwrap();
        let engine = &session.modules["01"];
        let hidden = [0x04, 0x20, 0x00, 0x50];
        let body = session.read("09").await.unwrap();
        assert!(!body.faults.is_empty());
        assert!(session.read("15").await.is_err());

        let fault = [0x03, 0x01, 0x00, 0x09];
        engine.ecu.lock().unwrap().dtcs.push(fault);
        let evidence = session.read("01").await.unwrap();
        assert_eq!(
            evidence.faults.iter().filter(|row| **row == fault).count(),
            2
        );
        assert!(!evidence.faults.contains(&hidden));

        let mut missing_duplicate = evidence.clone();
        missing_duplicate.faults.pop();
        assert!(session.apply(&missing_duplicate).is_err());
        assert_eq!(session.read("01").await.unwrap(), evidence);
        let mut unselected = evidence.clone();
        unselected.address = "15".into();
        assert!(session.apply(&unselected).is_err());
        let mut wrong_mask = evidence.clone();
        wrong_mask.mask = 0xff;
        assert!(session.apply(&wrong_mask).is_err());

        session.apply(&evidence).unwrap();
        assert_eq!(engine.ecu.lock().unwrap().dtcs, [hidden]);
        assert!(session.read("01").await.unwrap().faults.is_empty());
        assert_eq!(session.read("09").await.unwrap(), body);
        assert!(session.apply(&evidence).is_err());
    }

    #[tokio::test]
    async fn stale_identity_or_changed_faults_are_rejected_without_removal() {
        let session = ClearSession::start().unwrap();
        let engine = &session.modules["01"];
        let evidence = session.read("01").await.unwrap();
        let faults_before = engine.ecu.lock().unwrap().dtcs.clone();
        let extra_record = [0x11, 0x11, 0x11, 0x08];
        engine.ecu.lock().unwrap().dtcs.push(extra_record);
        assert!(
            session
                .apply(&evidence)
                .unwrap_err()
                .contains("visible faults")
        );
        {
            let mut ecu = engine.ecu.lock().unwrap();
            assert_eq!(ecu.dtcs.pop(), Some(extra_record));
            let (_, part) = ecu
                .dids
                .iter_mut()
                .find(|(id, _)| *id == ident::PART_NUMBER)
                .unwrap();
            *part = b"SIM-SUBSTITUTE".to_vec();
        }
        assert!(session.read("01").await.unwrap_err().contains("fixture"));
        assert!(session.apply(&evidence).unwrap_err().contains("identity"));
        assert_eq!(engine.ecu.lock().unwrap().dtcs, faults_before);
    }
}
