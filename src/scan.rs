//! The scan: find the fitted control modules, read what each says about
//! itself, and read its stored faults. Nothing here writes to a module, and
//! [`crate::guard`] refuses to transmit anything that would.
//!
//! The only state a scan can change in the car is the diagnostic session of a
//! module, and only when [`ScanOptions::extended_session_fallback`] is set.

use std::fmt;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use automotive::can::{AsyncCanAdapter, CanAdapter, Identifier};
use automotive::protocols::uds::{
    Error as UdsError, NegativeResponseCode, ReportType, RequestOutcome, ServiceIdentifier,
    SessionType, UDSClient, UDSConfig,
};
use automotive::transports::isotp::{IsoTP, IsoTPConfig};
use automotive::{Error, Stream, StreamExt, Transport};

use crate::dtc::{self, Dtc};
use crate::guard::ReadOnly;
use crate::ident::{self, Identification};
use crate::modules::{self, GATEWAY_REQUEST_ID, KnownModule};
use crate::report::{InstallationListReport, SelectedModuleReport};

/// Byte VW testers pad their frames with.
const TESTER_PADDING: u8 = 0x55;
/// Upper bound for one request, so a module that keeps answering "response
/// pending" cannot hold the scan forever.
const REQUEST_CAP: Duration = Duration::from_secs(10);
/// Modules asked for the vehicle identification number, in this order.
const VIN_SOURCES: [u32; 2] = [GATEWAY_REQUEST_ID, 0x7E0];
pub(crate) const DEFAULT_DTC_STATUS_MASK: u8 = 0xAE;

#[derive(Debug, Clone, Copy)]
pub struct ScanOptions {
    /// How long to wait for a module's first answer before calling it absent.
    /// The gateway stays silent for a module that is not fitted.
    pub probe_timeout: Duration,
    /// How long a complete answer may take once a module is known to be there.
    /// Longer than the probe: a long fault list arrives in many frames.
    pub response_timeout: Duration,
    /// Which faults to ask for: a module returns the entries that have at
    /// least one of these status bits set.
    ///
    /// `0xAE` is what VW scan tools send. It leaves out three bits: the two
    /// "test not completed" bits (0x10, 0x40), which are not faults, and
    /// "test failed" (0x01). On a module that implements every status bit the
    /// last costs nothing, since a failing test sets other bits too. On one
    /// that implements only a few, a fault that is failing but not yet
    /// confirmed is not returned.
    pub dtc_status_mask: u8,
    /// Open the extended session on a module that refuses a read in the
    /// default one. Off by default: it is workshop mode, some modules reduce
    /// function in it, and it must not be used on a moving car.
    pub extended_session_fallback: bool,
}

impl Default for ScanOptions {
    fn default() -> Self {
        Self {
            probe_timeout: Duration::from_millis(500),
            response_timeout: Duration::from_secs(2),
            dtc_status_mask: DEFAULT_DTC_STATUS_MASK,
            extended_session_fallback: false,
        }
    }
}

/// A module address to talk to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target {
    pub request_id: u32,
    pub response_id: u32,
    pub known: Option<&'static KnownModule>,
}

impl Target {
    pub fn new(request_id: u32) -> Self {
        Self {
            request_id,
            response_id: modules::response_id(request_id),
            known: modules::lookup(request_id),
        }
    }
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.known {
            Some(module) => write!(f, "{} {}", module.address, module.name)?,
            None => write!(f, "?? unknown module")?,
        }
        write!(f, " (0x{:03X})", self.request_id)
    }
}

/// How the list of modules to ask was obtained.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Discovery {
    /// The gateway's installation list.
    InstallationList,
    /// The gateway gave no usable list, so every known address was tried.
    /// [`ScanReport::sweep_reason`] says why.
    TableSweep,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleReport {
    pub target: Target,
    pub ident: Identification,
    /// The stored faults, or why they could not be read.
    pub faults: Result<Vec<Dtc>, String>,
    /// The scan asked this module to open the extended session. After a
    /// refusal this is `false`; after an unclear answer it stays `true`,
    /// because the module may have switched.
    pub extended_session: bool,
    /// Why reading stopped before every identifier was asked, when it did.
    /// Fields after that point are `None` because they were never requested.
    pub incomplete: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanReport {
    pub discovery: Discovery,
    /// Why the gateway's installation list was not used, when it was not.
    pub sweep_reason: Option<String>,
    pub vin: Option<String>,
    /// Modules that answered and gave at least something.
    pub modules: Vec<ModuleReport>,
    /// Addresses whose confirmed probe went unanswered.
    pub silent: Vec<Target>,
    /// Addresses where the link or diagnostic exchange failed before a
    /// useful module result was available.
    pub failed: Vec<(Target, String)>,
    /// Installation-list nodes this tool cannot address yet.
    pub unsupported_nodes: Vec<u8>,
}

impl ScanReport {
    /// The scan is unreliable when it has no module results or any failed
    /// module reads. The command-line tool exits non-zero on this. A report can
    /// still hold a module marked incomplete or with an unread fault list.
    pub fn is_unreliable(&self) -> bool {
        self.modules.is_empty() || !self.failed.is_empty()
    }
}

/// Scan the car reachable through `adapter`.
///
/// The adapter is taken by value and put behind [`ReadOnly`], so every frame
/// of the scan passes the guard and nothing can be sent around it.
pub async fn scan(adapter: impl CanAdapter + Send + 'static, options: &ScanOptions) -> ScanReport {
    let guarded = ReadOnly::new(adapter, options.extended_session_fallback);
    let can = AsyncCanAdapter::new(guarded);

    let found = discover(&can, options).await;
    let mut report = ScanReport {
        discovery: found.discovery,
        sweep_reason: found.sweep_reason,
        vin: None,
        modules: Vec::new(),
        silent: Vec::new(),
        failed: Vec::new(),
        unsupported_nodes: found.unsupported_nodes,
    };
    for target in found.targets {
        match scan_module(&can, target, options).await {
            Ok(Some((module, vin))) => {
                report.vin = report.vin.take().or(vin);
                report.modules.push(module);
            }
            Ok(None) => report.silent.push(target),
            Err(error) => report.failed.push((target, error.to_string())),
        }
    }
    report
}

/// Read the gateway installation list through the guard, without a table sweep.
pub async fn list_modules(
    adapter: impl CanAdapter + Send + 'static,
    options: &ScanOptions,
) -> InstallationListReport {
    let can = AsyncCanAdapter::new(ReadOnly::new(adapter, false));
    let gateway = Target::new(GATEWAY_REQUEST_ID);
    InstallationListReport::from_bitmap(read_installation_list(&can, gateway, options).await)
}

/// Read one module by its logical address through the guard, without discovery.
pub async fn read_module(
    adapter: impl CanAdapter + Send + 'static,
    options: &ScanOptions,
    address: &str,
) -> SelectedModuleReport {
    let Some(known) = modules::KNOWN
        .iter()
        .find(|module| module.address.eq_ignore_ascii_case(address))
    else {
        return SelectedModuleReport::unknown_address(address.to_ascii_uppercase());
    };
    let guarded = ReadOnly::new(adapter, options.extended_session_fallback);
    let can = AsyncCanAdapter::new(guarded);
    read_selected_module(&can, options, known).await
}

async fn read_selected_module(
    can: &AsyncCanAdapter,
    options: &ScanOptions,
    known: &KnownModule,
) -> SelectedModuleReport {
    let target = Target::new(known.request_id);
    let result = scan_module(can, target, options)
        .await
        .map_err(|error| error.to_string());
    SelectedModuleReport::from_read(known.address, target, result)
}

pub struct SimulatedEngineBenchmark {
    pub address: &'static str,
    pub attempts: usize,
    pub successes: usize,
    pub elapsed: Duration,
}

/// Time ten guarded direct engine reads against the virtual bus.
pub async fn benchmark_simulated_engine(
    adapter: crate::vbus::VirtualCan,
) -> SimulatedEngineBenchmark {
    run_engine_benchmark(adapter).await
}

async fn run_engine_benchmark(
    adapter: impl CanAdapter + Send + 'static,
) -> SimulatedEngineBenchmark {
    const ATTEMPTS: usize = 10;
    let known = modules::KNOWN
        .iter()
        .find(|module| module.address == "01")
        .expect("engine address exists in the simulated module table");
    let options = ScanOptions::default();
    let can = AsyncCanAdapter::new(ReadOnly::new(adapter, false));
    let mut successes = 0;
    let start = Instant::now();
    for _ in 0..ATTEMPTS {
        successes += usize::from(read_selected_module(&can, &options, known).await.success());
    }
    SimulatedEngineBenchmark {
        address: known.address,
        attempts: ATTEMPTS,
        successes,
        elapsed: start.elapsed(),
    }
}

struct Found {
    discovery: Discovery,
    sweep_reason: Option<String>,
    targets: Vec<Target>,
    unsupported_nodes: Vec<u8>,
}

/// The modules to ask: from the gateway's installation list when it gives
/// one, otherwise every address in the built-in table.
async fn discover(can: &AsyncCanAdapter, options: &ScanOptions) -> Found {
    let gateway = Target::new(GATEWAY_REQUEST_ID);
    let bitmap = match read_installation_list(can, gateway, options).await {
        Ok(bitmap) => bitmap,
        Err(reason) => {
            let sweep = modules::KNOWN.iter().map(|m| Target::new(m.request_id));
            return Found {
                discovery: Discovery::TableSweep,
                sweep_reason: Some(reason),
                targets: sweep.collect(),
                unsupported_nodes: Vec::new(),
            };
        }
    };

    // The gateway does not list itself.
    let mut targets = vec![gateway];
    let mut unsupported_nodes = Vec::new();
    for node in modules::nodes_in_installation_list(&bitmap) {
        match modules::request_id_for_node(node) {
            Some(GATEWAY_REQUEST_ID) => {}
            Some(request_id) => targets.push(Target::new(request_id)),
            // Node 0 is the broadcast address, never a module. It was set in
            // the one published list this was checked against.
            None if node == 0 => {}
            None => unsupported_nodes.push(node),
        }
    }
    Found {
        discovery: Discovery::InstallationList,
        sweep_reason: None,
        targets,
        unsupported_nodes,
    }
}

/// The gateway's installation list, or why there is none to use.
async fn read_installation_list(
    can: &AsyncCanAdapter,
    gateway: Target,
    options: &ScanOptions,
) -> Result<Vec<u8>, String> {
    let transport = open(can, gateway).map_err(|error| error.to_string())?;
    let uds = client(&transport, options.response_timeout);
    let answer = uds.read_data_by_identifier(ident::INSTALLATION_LIST).await;
    match transport.check_initial_timeout(answer) {
        Ok(bitmap) if bitmap.len() == 32 => Ok(bitmap),
        Ok(bitmap) => Err(format!("its list has {} bytes, not 32", bitmap.len())),
        // The send was confirmed and UDS saw no complete response.
        Err(Error::Timeout) => Err("no answer".into()),
        Err(Error::UDSError(UdsError::NegativeResponse(code))) => Err(refused(code)),
        Err(error) => Err(error.to_string()),
    }
}

/// `Ok(None)` after a confirmed probe goes unanswered, `Err` on a failed
/// probe or a read failure before a useful module result is available.
pub(crate) async fn scan_module(
    can: &AsyncCanAdapter,
    target: Target,
    options: &ScanOptions,
) -> automotive::Result<Option<(ModuleReport, Option<String>)>> {
    let transport = open(can, target)?;

    // TesterPresent fits one frame each way and changes no stored data, so it
    // is the cheapest way to learn whether anything is there. Like any
    // request it restarts the module's session timer.
    let probe = client(&transport, options.probe_timeout);
    match transport.check_initial_timeout(probe.tester_present().await) {
        Ok(()) | Err(Error::UDSError(UdsError::NegativeResponse(_))) => {}
        Err(Error::Timeout) => return Ok(None),
        Err(error) => return Err(error),
    }

    let uds = client(&transport, options.response_timeout);
    let mut session = Session {
        uds: &uds,
        transport: &transport,
        fallback_allowed: options.extended_session_fallback,
        may_extend: options.extended_session_fallback,
        extended: false,
    };

    // Read one identifier at a time and stop at the first error that is not
    // a plain refusal: what was read so far is still worth reporting.
    let mut ident = Identification::default();
    let mut vin = None;
    let mut stopped: Option<(u16, Error)> = None;
    {
        let wants_vin = VIN_SOURCES.contains(&target.request_id);
        let fields = [
            (ident::PART_NUMBER, &mut ident.part_number),
            (ident::SOFTWARE_VERSION, &mut ident.software_version),
            (ident::HARDWARE_NUMBER, &mut ident.hardware_number),
            (ident::HARDWARE_VERSION, &mut ident.hardware_version),
            (ident::SYSTEM_NAME, &mut ident.system_name),
            (ident::ODX_NAME, &mut ident.odx_name),
        ];
        let reads = fields
            .into_iter()
            .chain(wants_vin.then_some((ident::VIN, &mut vin)));
        for (did, field) in reads {
            match session.text(did).await {
                Ok(value) => *field = value,
                Err(error) => {
                    stopped = Some((did, error));
                    break;
                }
            }
        }
    }

    let faults = match &stopped {
        // The module answered, only not in a form we accept: the exchange is
        // over, so the fault read can still be asked.
        None | Some((_, Error::UDSError(_))) => session.faults(options.dtc_status_mask).await,
        // It went quiet or the link failed. Asking again would only wait.
        Some((_, error)) => {
            let nothing_read = ident == Identification::default() && vin.is_none();
            if nothing_read && !session.extended {
                return Err(error.clone());
            }
            Err(error.to_string())
        }
    };

    let module = ModuleReport {
        target,
        ident,
        faults,
        extended_session: session.extended,
        incomplete: stopped.map(|(did, error)| format!("stopped at 22 {did:04X}: {error}")),
    };
    Ok(Some((module, vin)))
}

fn open(can: &AsyncCanAdapter, target: Target) -> automotive::Result<ObservedTransport<'_>> {
    let config = IsoTPConfig::builder(Identifier::standard(target.request_id)?)
        .rx_id(Identifier::standard(target.response_id)?)
        .padding(TESTER_PADDING)
        .build()?;
    Ok(ObservedTransport {
        isotp: IsoTP::new(can, config),
        confirmed: AtomicBool::new(false),
        response_started: AtomicBool::new(false),
    })
}

// Requests on this transport are sequential. UDS subscribes before sending,
// then uses Error::Timeout for send, receive and the whole exchange cap.
struct ObservedTransport<'a> {
    isotp: IsoTP<'a>,
    confirmed: AtomicBool,
    response_started: AtomicBool,
}

impl Transport for ObservedTransport<'_> {
    async fn send(&self, data: &[u8]) -> automotive::Result<()> {
        self.isotp.send(data).await?;
        self.confirmed.store(true, Ordering::Relaxed);
        Ok(())
    }

    fn recv(&self) -> impl Stream<Item = automotive::Result<Vec<u8>>> + Unpin + '_ {
        self.confirmed.store(false, Ordering::Relaxed);
        self.response_started.store(false, Ordering::Relaxed);
        Transport::recv(&self.isotp).map(|result| {
            // Idle transport polls do not indicate a response. An active
            // transfer timeout or a pending UDS PDU does.
            if !matches!(result, Err(Error::IdleTimeout)) {
                self.response_started.store(true, Ordering::Relaxed);
            }
            result
        })
    }
}

impl ObservedTransport<'_> {
    fn check_timeout<T>(&self, result: automotive::Result<T>) -> automotive::Result<T> {
        if matches!(result, Err(Error::Timeout)) && !self.confirmed.load(Ordering::Relaxed) {
            return Err(
                io::Error::new(io::ErrorKind::TimedOut, "transmit confirmation timed out").into(),
            );
        }
        result
    }

    fn check_initial_timeout<T>(&self, result: automotive::Result<T>) -> automotive::Result<T> {
        let result = self.check_timeout(result);
        if matches!(result, Err(Error::Timeout)) && self.response_started.load(Ordering::Relaxed) {
            return Err(io::Error::new(io::ErrorKind::TimedOut, "response timed out").into());
        }
        result
    }
}

fn client<T: Transport>(transport: &T, answer_within: Duration) -> UDSClient<'_, T> {
    let config = UDSConfig::builder()
        .p2_timeout(answer_within)
        .request_timeout(REQUEST_CAP)
        // Keep our own timing: a module reports 50 ms, which is its own limit
        // and leaves no room for the gateway and the adapter in between.
        .use_server_timing(false)
        .build();
    UDSClient::with_config(transport, config)
}

/// Reads from one module, with the one retry the session fallback allows.
struct Session<'c, 't, 'can> {
    uds: &'c UDSClient<'t, ObservedTransport<'can>>,
    transport: &'t ObservedTransport<'can>,
    /// The caller allowed the extended session.
    fallback_allowed: bool,
    /// It is still worth asking this module for it.
    may_extend: bool,
    /// The scan asked for it and was not refused.
    extended: bool,
}

impl Session<'_, '_, '_> {
    /// An identifier's value as text. `None` when the module refuses it or
    /// has nothing but padding there.
    async fn text(&mut self, did: u16) -> automotive::Result<Option<String>> {
        loop {
            let result = self.uds.read_data_by_identifier(did).await;
            match self.transport.check_timeout(result) {
                Ok(raw) => {
                    let text = ident::decode_text(&raw);
                    return Ok((!text.is_empty()).then_some(text));
                }
                Err(Error::UDSError(UdsError::NegativeResponse(code))) => {
                    if !self.extend_after(code).await? {
                        return Ok(None);
                    }
                }
                Err(error) => return Err(error),
            }
        }
    }

    /// The stored faults matching `mask`, or the reason they are not available.
    async fn faults(&mut self, mask: u8) -> Result<Vec<Dtc>, String> {
        loop {
            let answer = self
                .uds
                .request(
                    ServiceIdentifier::ReadDTCInformation,
                    Some(ReportType::ReportDTCByStatusMask.as_raw()),
                    Some(&[mask]),
                )
                .await;
            match self.transport.check_timeout(answer) {
                // The answer starts with the status availability mask.
                Ok(RequestOutcome::PositiveResponse(data)) => {
                    return match data.split_first() {
                        Some((_availability, records)) => {
                            dtc::parse_records(records).map_err(|e| e.to_string())
                        }
                        None => Err("answer is missing its status availability mask".into()),
                    };
                }
                Ok(RequestOutcome::Suppressed) => return Err("no answer".into()),
                Err(Error::UDSError(UdsError::NegativeResponse(code))) => {
                    match self.extend_after(code).await {
                        Ok(true) => {}
                        Ok(false) => return Err(self.refusal(code)),
                        Err(error) => return Err(format!("session request: {error}")),
                    }
                }
                Err(error) => return Err(error.to_string()),
            }
        }
    }

    /// After a refusal: open the extended session if that is what the module
    /// asked for and the fallback allows it. `true` means "ask again".
    async fn extend_after(&mut self, code: NegativeResponseCode) -> automotive::Result<bool> {
        if !needs_other_session(code) || !self.may_extend || self.extended {
            return Ok(false);
        }
        // Set before the answer is known: if the answer is lost or malformed
        // the module may have switched all the same, and the report must not
        // say it was left alone.
        self.extended = true;
        let result = self
            .uds
            .diagnostic_session_control(SessionType::ExtendedDiagnostic)
            .await;
        match self.transport.check_timeout(result) {
            Ok(_) => Ok(true),
            // A clear refusal: the module did not switch, and will not.
            Err(Error::UDSError(UdsError::NegativeResponse(_))) => {
                self.extended = false;
                self.may_extend = false;
                Ok(false)
            }
            Err(error) => Err(error),
        }
    }

    fn refusal(&self, code: NegativeResponseCode) -> String {
        let hint = match (needs_other_session(code), self.fallback_allowed) {
            (true, false) => "; needs the extended session",
            (true, true) if !self.extended => "; the module also refused the extended session",
            _ => "",
        };
        format!("{}{hint}", refused(code))
    }
}

fn refused(code: NegativeResponseCode) -> String {
    let hint = if code == NegativeResponseCode::SecurityAccessDenied {
        "; use an authorized diagnostic tool for this read"
    } else {
        ""
    };
    format!("refused: {code:?} (0x{:02X}){hint}", code.as_raw())
}

fn needs_other_session(code: NegativeResponseCode) -> bool {
    matches!(
        code,
        NegativeResponseCode::ServiceNotSupportedInActiveSession
            | NegativeResponseCode::SubFunctionNotSupportedInActiveSession
    )
}

impl fmt::Display for ScanReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "VIN: {}", self.vin.as_deref().unwrap_or("not read"))?;
        match (self.discovery, &self.sweep_reason) {
            (Discovery::InstallationList, _) => {
                writeln!(f, "Modules found by: gateway installation list")?
            }
            (Discovery::TableSweep, reason) => writeln!(
                f,
                "Modules found by: sweep of known addresses (gateway list not used: {})",
                reason.as_deref().unwrap_or("unknown reason")
            )?,
        }

        if self.modules.is_empty() && self.failed.is_empty() {
            writeln!(f)?;
            writeln!(
                f,
                "Nothing answered. Check the cable, the ignition and the bitrate."
            )?;
        }

        for module in &self.modules {
            writeln!(f)?;
            writeln!(f, "{}", module.target)?;
            let ident = &module.ident;
            let fields = [
                ("part number", &ident.part_number),
                ("software", &ident.software_version),
                ("hardware", &ident.hardware_number),
                ("hw version", &ident.hardware_version),
                ("system", &ident.system_name),
                ("data set", &ident.odx_name),
            ];
            for (label, value) in fields {
                if let Some(value) = value {
                    writeln!(f, "  {label:<12} {value}")?;
                }
            }
            if let Some(reason) = &module.incomplete {
                writeln!(f, "  incomplete   {reason}")?;
            }
            if module.extended_session {
                writeln!(f, "  session      extended (requested by this scan)")?;
            }
            match &module.faults {
                Ok(faults) if faults.is_empty() => writeln!(f, "  faults       none")?,
                Ok(faults) => {
                    writeln!(f, "  faults       {}", faults.len())?;
                    for fault in faults {
                        writeln!(f, "    {fault}")?;
                    }
                }
                Err(reason) => writeln!(f, "  faults       not read ({reason})")?,
            }
        }

        if !self.silent.is_empty() {
            writeln!(f)?;
            writeln!(f, "No answer from:")?;
            for target in &self.silent {
                writeln!(f, "  {target}")?;
            }
            if self.discovery == Discovery::InstallationList {
                writeln!(
                    f,
                    "  (a module the gateway lists may be absent, or may answer only on\n   29-bit or extended addressing, which this tool does not speak)"
                )?;
            }
        }
        if !self.failed.is_empty() {
            writeln!(f)?;
            writeln!(f, "Scan failures:")?;
            for (target, error) in &self.failed {
                writeln!(f, "  {target}: {error}")?;
            }
        }
        if !self.unsupported_nodes.is_empty() {
            writeln!(f)?;
            let nodes: Vec<String> = self
                .unsupported_nodes
                .iter()
                .map(|node| format!("0x{node:02X}"))
                .collect();
            writeln!(
                f,
                "Listed by the gateway but not addressable by this tool yet (probably 29-bit, unconfirmed): {}",
                nodes.join(", ")
            )?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::{
        collections::VecDeque,
        sync::{Arc, Mutex},
    };

    use automotive::can::Frame;

    use super::*;
    use crate::{sim, vbus};

    struct Spy {
        inner: vbus::VirtualCan,
        sent: Arc<Mutex<Vec<Frame>>>,
        fail_transmit: bool,
    }

    impl CanAdapter for Spy {
        fn send(&mut self, frames: &mut VecDeque<Frame>) -> automotive::Result<()> {
            self.sent.lock().unwrap().extend(frames.iter().cloned());
            if self.fail_transmit && !frames.is_empty() {
                return Err(std::io::Error::other("SIM benchmark transmit failure").into());
            }
            self.inner.send(frames)
        }

        fn recv(&mut self) -> automotive::Result<Vec<Frame>> {
            self.inner.recv()
        }
    }

    struct NoConfirmation(vbus::VirtualCan);

    impl CanAdapter for NoConfirmation {
        fn send(&mut self, frames: &mut VecDeque<Frame>) -> automotive::Result<()> {
            self.0.send(frames)
        }

        fn recv(&mut self) -> automotive::Result<Vec<Frame>> {
            let mut frames = self.0.recv()?;
            frames.retain(|frame| !frame.loopback);
            Ok(frames)
        }
    }

    #[tokio::test]
    async fn request_cap_before_transmit_confirmation_is_a_failure() {
        let (tester, car) = vbus::pair();
        let tester = AsyncCanAdapter::new(ReadOnly::new(NoConfirmation(tester), false));
        let car = AsyncCanAdapter::new(car);
        let target = Target::new(0x7E0);
        let transport = open(&tester, target).unwrap();
        let uds = UDSClient::with_config(
            &transport,
            UDSConfig::builder()
                .request_timeout(Duration::from_millis(100))
                .build(),
        );
        let frames = car.recv();
        tokio::pin!(frames);
        let (result, observed) = tokio::join!(
            uds.tester_present(),
            tokio::time::timeout(Duration::from_secs(1), frames.next())
        );

        assert_eq!(observed.unwrap().unwrap().data()[..3], [0x02, 0x3E, 0x00]);
        let error = transport.check_initial_timeout(result).unwrap_err();
        assert_eq!(error.to_string(), "transmit confirmation timed out");
    }

    #[tokio::test]
    async fn pending_probe_response_followed_by_timeout_is_a_failure() {
        let (tester, car) = vbus::pair();
        let tester = AsyncCanAdapter::new(ReadOnly::new(tester, false));
        let car = AsyncCanAdapter::new(car);
        let target = Target::new(0x7E0);
        let transport = open(&tester, target).unwrap();
        let uds = UDSClient::with_config(
            &transport,
            UDSConfig::builder()
                .p2_timeout(Duration::from_secs(1))
                .p2_star_timeout(Duration::from_millis(20))
                .build(),
        );

        let requests = car.recv_filter(|frame| {
            frame
                .id()
                .is_some_and(|id| id.as_raw() == target.request_id)
        });
        tokio::pin!(requests);
        let (result, ()) = tokio::join!(uds.tester_present(), async {
            tokio::time::timeout(Duration::from_secs(1), requests.next())
                .await
                .unwrap()
                .unwrap();
            let response = Frame::new(
                0,
                Identifier::standard(target.response_id).unwrap(),
                &[0x03, 0x7F, 0x3E, 0x78],
            )
            .unwrap();
            car.send(&response).await.unwrap();
        });

        let error = transport.check_initial_timeout(result).unwrap_err();
        assert_eq!(error.to_string(), "response timed out");

        // The next request sees confirmed silence, with no pending response
        // carried over from the previous exchange.
        let idle = client(&transport, Duration::from_millis(20));
        let result = transport.check_initial_timeout(idle.tester_present().await);
        assert!(matches!(result, Err(Error::Timeout)), "{result:?}");
    }

    #[tokio::test]
    async fn benchmark_sends_only_direct_read_frames_to_the_engine() {
        let (inner, car) = vbus::pair();
        let _car = sim::SimCar::start(car, sim::demo_car()).unwrap();
        let sent = Arc::new(Mutex::new(Vec::new()));
        let result = run_engine_benchmark(Spy {
            inner,
            sent: Arc::clone(&sent),
            fail_transmit: false,
        })
        .await;
        assert_eq!(result.attempts, 10);
        assert_eq!(result.successes, result.attempts);

        let sent = sent.lock().unwrap();
        let mut probes = 0;
        let mut fault_reads = 0;
        for frame in sent.iter() {
            assert_eq!(frame.id().unwrap().as_raw(), 0x7E0);
            match frame.data() {
                [0x02, 0x3E, 0x00, ..] => probes += 1,
                [0x03, 0x19, 0x02, 0xAE, ..] => fault_reads += 1,
                [
                    0x03,
                    0x22,
                    0xF1,
                    0x87 | 0x89 | 0x91 | 0xA3 | 0x97 | 0x9E | 0x90,
                    ..,
                ]
                | [0x30, 0x00, 0x00, ..] => {}
                data => panic!("unexpected benchmark frame: {data:02X?}"),
            }
        }
        assert_eq!(probes, 10);
        assert_eq!(fault_reads, probes);
    }

    #[tokio::test]
    async fn benchmark_keeps_counting_attempts_after_a_transmit_failure() {
        let (inner, car) = vbus::pair();
        let _car = sim::SimCar::start(car, sim::demo_car()).unwrap();
        let result = run_engine_benchmark(Spy {
            inner,
            sent: Arc::default(),
            fail_transmit: true,
        })
        .await;
        assert_eq!(result.attempts, 10);
        assert_eq!(result.successes, 0);
    }
}
