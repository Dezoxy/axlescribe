# Roadmap

The first real-car target is a **2013 Audi Q3 (8U)** connected to the owner's
**Mac** through their existing **HEX-V2 USB cable**. Their working setup
uses the Badrax loader and VCDS running under Wine on macOS.
The goal is to read diagnostic trouble codes (DTCs) and eventually clear
faults on multiple selected modules in one action. The roadmap includes a
desktop app, a terminal UI and a local web app.

Today the scanner runs against a simulated MQB car. The first-generation
Q3 is a PQ35 vehicle. Ross-Tech documents direct CAN diagnostics and lists
Q3 8U modules including a UDS instrument cluster. The gateway discovery
method, CAN addresses and diagnostic services supported by the target car
still need verification. [Platform background][q3-platform] ·
[Ross-Tech CAN coverage][can-coverage] · [Q3 module reference][q3-modules]

## Rust layers and CLI delivery

One Cargo package contains the shared Rust library and thin CLI. The MQB
simulator and saved-file importer are independent report sources. The CLI
already supports [English Auto-Scan import](diagnostics.md#saved-auto-scan-import)
from UTF-8 and Windows-1252 files, [controller inspection](diagnostics.md#inspect-saved-controllers),
and [comparison of two scans](diagnostics.md#compare-saved-scans). It processes
reports in memory and writes text or versioned JSON to stdout or a new file.
Synthetic fixtures
cover complete and interrupted reports, and saved Q3 exports were checked
privately. Unread controllers retain unknown fault results.

## Evidence from the sibling VCDS project

The owner's Badrax VCDS v1.6 app completed a Q3 scan with the existing
HEX-V2 and exports logs to `Documents/VCDS Logs` on session close. The
[Q3 coverage inventory](q3-coverage.md) matches the saved scan to installed
VCDS filenames and records successful, partial and interrupted discovery.
The gateway-list format and per-controller addressing still need evidence.
The English catalog has been copied and verified in the owner's worktree.
Use and redistribution rights remain open.

## Badrax pack and HEX-V2 on the Mac

Ross-Tech supports the HEX-V2 with Windows VCDS over USB. The cable
enumerates as USB HID and lacks generic serial pass-through. Ross-Tech
excludes third-party software support. The Badrax export establishes file
exchange. A supported live interface on the Mac that exposes pre-send
frame control and distinguishes an unconfirmed send from a confirmed send
with no reply remains unverified. [HEX-V2 specifications][hex-v2] ·
[Interface comparison][ross-tech-interfaces] ·
[Third-party software FAQ][ross-tech-third-party]

The [offline trace reader](diagnostics.md#inspect-a-saved-hex-v2-usb-trace)
reads the Wine `badraxusb` metadata saved in the sibling
`vcds-parallels-solution` checkout. The three archived `USB-Trace.log`
files are under `private/usb-trace.*/` and `private/usb-restart-trace.*/`.
All 6,045 events in those files matched an independent reading, including
3,199 input callbacks and 2,823 output calls. The longest input interval
in a whole file was 109,606 ms, including time outside the scan window.
The sibling's `INVESTIGATION.md` records the separately timed scan windows.
In three failed gateway attempts, four USB writes completed during each
roughly 4.8-second pause between input callbacks. Their CAN transmission
outcomes are unknown.

With the cable on Mac USB and its OBD plug disconnected, the observers
counted zero reports in their idle windows at the VCDS controller picker.
After one Engine selection, macOS accepted 33 writes of 64 bytes with HID
report ID 1. All fit the single-fragment rule. A separate Engine selection
produced 48 incoming 64-byte reports with ID 2. Of these, 37 fit the
single-fragment rule and 11 formed four complete, ordered multipart runs.
The four candidate header bytes are report ID, fragment payload length
(at most 60 bytes), fragment number (starting at 1) and fragment count.
Private evidence is in the main checkout under
`captures/engine-outbound-01` and `captures/engine-aggregate-01`.

The historical real-car evidence matches three successful scans from two
archive sessions. Each report contains 20 controller sections and the same
engine part number. The archives lack per-read timestamps and USB
payloads, so the engine part number cannot be tied to a USB report. The timing
comparison is in the main checkout under `captures/vcds-timing-evidence`.

The macOS [USB descriptor probe](diagnostics.md#probe-the-hex-v2-usb-descriptor)
was verified on the owner’s Mac with the black cable connected by USB
and disconnected from the vehicle. It returned the matching VID/PID,
USB device release and one configuration. This check covers the standard
USB descriptor.

Live HEX-V2 scanning remains pending. It requires evidence defining how
this cable represents a diagnostic request, response and error in its HID
reports, which CAN frames the host controls and which the cable generates,
and how to distinguish a confirmed CAN transmission with no ECU reply
from an unconfirmed send. The USB framing observations leave those
mappings open. A future adapter must meet the existing frame guard and be
verified on a separately approved bench.

## Red VNCI 6154A on the Mac

Live USB inventory on the Mac showed the red VNCI at `103a:6154` in
configuration 1, with no bound macOS network or diagnostic driver. Native
diagnostic access remains undocumented. The Mac has a configuration quirk
installed at `/Library/Extensions/VNCIPreferRNDIS.kext`. This codeless kext
selects the USB configuration used for Windows RNDIS networking. In the sibling
`vag-cars-upgrade` repository, see `docs/odis/vnci-mac-usb-fix.md` and the
quirk source at `scripts/macos/VNCIPreferRNDIS.kext/Contents/Info.plist`.

The sibling checkout's local archive at
`sessions/2026-10-19-vnci-cache-bypass-success.md`
records an ODIS Engineering PC-to-interface connection through Parallels
with the OBD plug disconnected. That test used Windows RNDIS and a modified
VW D-PDU 34.0.0 driver. AxleScribe has no verified VNCI transport. Raw CAN
visibility, pre-send frame control and CAN send confirmation remain unverified.
Step 19 requires a transport that lets the
current guard check raw frames before transmission and distinguishes an
unconfirmed send from a confirmed send with no reply.

The owner limited follow-up to archived evidence and excluded a VM run.
Live integration and the bench and vehicle checks at steps 19–22 remain
pending.

## 50 forward CLI steps

Steps 1–13 are complete. The [offline report examples](diagnostics.md#save-and-copy-local-reports)
cover save, copy and print with synthetic scans. Simulator checks exercise the
CLI's report and exit handling. The [Q3 inventory](q3-coverage.md#controllers-and-matching-files)
distinguishes observed identification from unverified protocol and read support.

Step 23 is implemented for the built-in MQB simulator. Step 24 is
partially implemented there for primary controller identification.
Step 25 covers saved fault details and step 26 covers supported-code
lookup for the synthetic engine.

### Next offline work

The owner's first two offline priorities have shipped in sequence:
[saved measurement-log replay](diagnostics.md#replay-a-saved-measurement-log)
and [standalone Q3 profile inspection](diagnostics.md#inspect-a-scan-profile).
Both operate on local files.

- **Measurement logs (steps 31 and 33).** Six local VCDS CSV exports
  contain seven recording sections, 1,637 sample rows and 17,890 readings
  across 28 distinct printed signal names. The values include both
  numbers and text. One file repeats its header and starts a new timeline.
  Sections contain 5, 7, 9 or 12 signals, each paired with a `TIME`
  column. Preserve each signal's name,
  timestamp, printed value, unit when supplied, and recording section.
  Use synthetic fixtures for
  repeated headers, differing timestamps, text readings and empty units.
  Test missing samples synthetically as well.
  Keep the original exports local. Step 32 ships synthetic recording and
  replay. Step 34 records offline cadence from these exports.
- **Q3 profiles (follow-up to step 13).** Read the bundled `8U` profile
  and the owner's `8UM` profile locally. Preserve the literal `00` in
  the factory row until its meaning is verified. The manual profile has
  27 explicit candidate addresses and its recorded run produced 13
  detailed sections. A separate auto-detect run listed 22 gateway
  entries and identified all 20 queried controllers. The inspector
  reports the matching profile rows. The
  [Q3 inventory](q3-coverage.md#scan-outcomes-to-exercise) records the
  separate run observations.

The same local logs folder contains two chart PDFs with time axes and
sensor labels, useful as examples for the planned graphs. Three saved
Auto-Scans contain 33 freeze-frame blocks in total, and a separate
controller report includes a voltage reading. These snapshots exercise
saved diagnostic detail at step 25. For replay, use the CSV timestamps.

Step 30 ships offline inspection, export and comparison for saved classic
block maps. Other map formats and live collection remain open.

**Next evidence needed (step 14).** The owner has no existing reference or
capture for this gateway variant that establishes its installation-list
request, response format and CAN address pairs. Leave the Q3 wire fixture
and dependent discovery test pending until that evidence is available.
Use the owner's HEX-V2 through saved files and wait for documented live
interface support. Catalog-use rights remain open at step 16.

### Saved Auto-Scans and local reports

1. **Preserve richer saved identification.** Import and detailed inspection expose optional schema v1 metadata for each controller and its numbered subsystems in report order. Synthetic tests cover printed part numbers, components, revisions, serial numbers, ASAM text and label and ROD references, preserving field ownership, unknown values, leading zeros and filename selectors. Existing fields retain their meaning, and the identity and fault comparison results stay the same when only the new metadata differs.
2. **Choose the next offline CLI report contract.** Decided. See [the approved contract](#approved-offline-report-contract).
3. **Support the approved local report export.** Import, controller inspection and comparison save their results in text or JSON with the available source, controller details, faults and unread outcomes intact.
4. **Verify report output destinations.** Tests cover copying from stdout, successful writes, refused overwrites, destination errors and saving results that exit 1.
5. **Preview a workshop report.** The CLI generates a self-contained HTML file from one saved scan for local browser printing, preserving the difference between unread and fault-free controllers.
6. **Apply workshop identity and branding.** The CLI preview shows the locally configured workshop name and can omit it with `--no-branding`.
7. **Verify interrupted scans across CLI output formats.** An export from discovery that stopped before the first controller keeps the source and incomplete outcome. A partial scan preserves its observed controller data.
8. **Verify successive-scan output through the CLI.** A comparison export for a synthetic earlier and later pair preserves changed fault status and unknown fault outcomes for an unread later controller.
9. **Document the offline workshop workflow.** A runnable example uses synthetic reports to cover import, inspect, compare, save and copy, and printing from the HTML preview.

#### Approved offline report contract

- `import`, `inspect` (list and detail), and `compare` accept an optional
  `--output <PATH>`. With the option, the command writes its result to that
  destination. Without it, the command prints the result to stdout.
- Text is the default. `--json` keeps the existing schema version 1 for
  each command. Both formats retain all identifiers their current output
  includes. Keep exports with real identifiers under `captures/`.
- Refuse any existing destination, including an input path or an alias of
  an input. Write every result the command produces, including partial
  results and `absent` or `planned_only` inspections that exit 1. Input,
  usage and destination errors leave no result artifact.
- Exports are for reading and scripting. Reopening them in AxleScribe is
  deferred.

Examples:

```bash
axlescribe import --output scan.txt tests/fixtures/sim-autoscan.txt
axlescribe inspect --json --output engine.json tests/fixtures/sim-autoscan.txt 01
axlescribe compare --json --output changes.json tests/fixtures/sim-autoscan.txt tests/fixtures/sim-followup.txt
```

### Simulator and frame guard

10. **Compare complete text and JSON simulation reports.** Binary tests match controller evidence in text and JSON for the simulated MQB car, including discovered controllers, identification, reported DTCs and unread results.
11. **Verify CLI behavior for degraded reads.** In-process tests run the CLI scan and output code against a simulated fallback, refused read and timeout, and verify diagnostics and exit status in both formats.
12. **Verify transmit failure propagation through the CLI.** Simulated tests cover a stricter transport guard refusing an opted-in session request and a separate adapter send failure. Both render diagnostics and return exit 1. A frame spy below the stricter guard observes allowed traffic and zero rejected frames.
    CLI tests also exercise unconfirmed probe sends and confirmed silence
    in direct and whole-car reads, and check the reason returned when a
    gateway inventory request lacks send confirmation.

### Q3 diagnostic coverage and the Badrax integration

13. **Complete the Q3 controller evidence inventory.** Required controller identities, logical addresses, protocols and supported reads each have a source or are marked unknown.
14. **Establish the Q3 gateway-list format.** Record the evidence for the format and the per-controller addressing used in the synthetic Q3 fixture.
15. **Exercise Q3 discovery offline.** The fixture covers successful and interrupted discovery and reports unsupported and unread controllers explicitly.
16. **Resolve catalog-use rights.** Record permitted uses and redistribution limits for diagnostic descriptions and metadata before incorporating catalog content into the app.
17. **Confirm whether Badrax has a supported live-read interface.** File exchange is verified. Ross-Tech documents HEX-V2 for Windows VCDS and excludes third-party software support. The owner selected the file workflow pending documentation of a supported live interface. [HEX-V2 specifications][hex-v2] · [Third-party software FAQ][ross-tech-third-party]
18. **Evaluate the HEX-V2 integration against the scan guard.** The offline
    reader covers archived USB events. The macOS probe reads the USB device
    descriptor. Live frame control and CAN transmit confirmation remain
    pending. See the [HEX-V2 evidence](#badrax-pack-and-hex-v2-on-the-mac).
19. **Decide on the live transport and bench scope.** The [red VNCI 6154A assessment](#red-vnci-6154a-on-the-mac) is pending for live integration. Record the owner's decision on the integration and any adapter, crate, request, address or policy changes. Secure explicit authorization before opening a real CAN interface or transmitting.
20. **Prove the selected transport on an approved bench.** The application
    distinguishes an unconfirmed probe send from a confirmed send with no
    reply in simulation. On the bench, compare the selected adapter's
    confirmation with observed CAN traffic, then exercise an approved read
    and response, a confirmed send with no reply and a disconnect.
21. **Set the first parked-Q3 scan scope.** Record the allowed read-only requests, reference scan procedure and stop conditions, and obtain separate owner approval for the real-car run.
22. **Validate the first read-only parked-Q3 scan.** Compare module identity and DTCs with the reference tool and record refused, unread and unsupported results.

### Read-only diagnostics and measurements

23. **Support module selection.** The CLI and shared engine support [gateway inventory and direct module reads](diagnostics.md#select-a-simulated-module) in the MQB simulator. The inventory reads only the gateway. A manual selection reads only the mapped controller and preserves unavailable, partial and failed outcomes. Real-Q3 verification follows the live-transport milestones.
24. **Add live advanced identification.** Partially implemented in the MQB
    simulator. Direct module reads show the primary controller's part number,
    software version, hardware number and version, component and dataset in
    text and JSON, including unavailable fields. Live subsystem and
    calibration identifiers still need source-backed read definitions and
    fixtures. Saved Auto-Scan subsystem records are covered by step 1.
25. **Add fault detail output.** Saved Auto-Scans expose printed fault
    descriptions, status and freeze frames through `import` and `inspect`.
    Repeated readings and unlabeled lines keep their place in each frame.
    The MQB simulator supplies fault codes and raw status bytes. Live
    descriptions and freeze frames still need a supported source.
26. **Add supported-code lookup.** Implemented for the MQB simulator.
    The [module lookup](diagnostics.md#look-up-supported-codes-in-the-simulator)
    shows the engine fixture's independent supported-code inventory
    alongside its reported faults. Coverage for other modules is unknown.
    Real controller coverage still requires an authorized data source.
27. **Add generic OBD-II vehicle and measurement reads.** Deferred by the
    owner. The proposed simulator VIN and engine RPM reads require new
    OBD-II requests. Keep the current transmit policy until the owner
    reopens this decision.
28. **Add generic OBD-II emissions status.** Pending protocol approval.
    Planned fixtures cover readiness, freeze frames, current, pending and
    permanent DTCs, and monitor results.
29. **Read service intervals.** Pending. A supported controller should
    report available oil and inspection intervals and mark unavailable
    values explicitly. The owner limited evidence gathering to the
    existing VCDS catalog and saved logs. Those sources do not yet
    establish a supported service-interval format.
30. **Read and export channel maps.** Measurement and adaptation maps from
    supported controllers can be saved and compared offline, with
    incomplete reads identified. The first offline increment ships
    [classic measuring-block CSV inspection](diagnostics.md#inspect-a-classic-measuring-block-map)
    and [comparison](diagnostics.md#compare-classic-measuring-block-maps)
    with text, JSON v1 and no-clobber export. Row warnings retain
    recoverable groups. Adaptation maps remain pending under the owner's
    existing-catalog-and-logs evidence scope. Vehicle collection remains
    open. Q3 UDS map compatibility needs its own sample.
31. **Support named measurements, measuring blocks and legacy single readings.**
    Partially implemented. Offline replay supports saved named readings
    and legacy Group A/B/C logs. Named readings retain signal IDs and
    per-signal timestamps. Legacy readings retain the printed group,
    one-based field and shared group timestamp. Legacy single-reading
    formats remain pending under the owner's existing-catalog-and-logs
    evidence scope.
32. **Record measurement logs.** Implemented for the deterministic
    [synthetic session](diagnostics.md#record-a-simulated-measurement-log).
    Its replay-compatible CSV preserves SIM signal labels, virtual
    timestamps, units and a timed missing sample. The recorder publishes
    only to a new local file.
33. **Verify replay through the CLI.** Implemented for saved Advanced
    Measuring Values and legacy Group A/B/C CSVs. The CLI replays each
    section in file order, sorts readings by timestamp and preserves
    recoverable observations with diagnostics in text and JSON exports.
    [Replay evidence and format](diagnostics.md#replay-a-saved-measurement-log).
34. **Validate high-rate logging where supported.** Offline cadence
    measured in six saved CSVs is 0.669–1.619 Hz across all 69 eligible
    signal recordings in seven sections. For each signal within its
    section, divide N−1 by the elapsed seconds from its first to last
    timestamp in CSV row order. All 17,890 exported readings had values
    and timestamps, with no duplicate or backward timestamps within a
    signal recording. High-rate validation remains open. These exports
    lack an active mode indicator and independent evidence of dropped
    samples, such as a sequence counter or expected and received counts.
35. **Add adapter status and support tools.** A connection test exposes available voltage and version details, plus a local debug export whose contents can be reviewed before sharing.
36. **Add benchmarking and expert timing controls.** Partially
    implemented. The simulator benchmark measures ten direct, guarded
    synthetic engine reads with the default scan timings.
    [Benchmark format](diagnostics.md#benchmark-the-simulated-engine).
    Expert timing overrides and live benchmarking remain deferred.

### Selected-module clearing and workshop functions

37. **Approve a separate bulk-clearing design.** The owner approved the
    [simulator design](architecture/decisions/0006-simulator-clearing-workflow.md)
    for explicitly selected `01` and `09` fixtures, confirmed visible faults,
    a synchronized pre-clear report and journal, and a stop on the first
    unsuccessful or unverified result. Step 38 covers implementation.
38. **Implement and test the approved clearing flow in simulation.**
    [Simulated clearing](diagnostics.md#clear-selected-simulated-faults)
    saves pre-clear evidence before asking for ordered confirmation of
    Engine, Central Electrics or both. The simulator removes only
    matching visible fixture faults and records action and guarded
    readback in a journal that can be inspected after the run. Synthetic
    and scripted tests exercise selection, cancellation, stale evidence,
    refusal, incomplete readback and journal recovery.
39. **Validate bulk clearing on an approved bench.** Requires a separate
    owner decision on the bench, transport and operation policy.
    Demonstrate selection enforcement, per-module outcomes and
    interrupted-operation handling before requesting approval for any
    parked-car trial.
40. **Validate and release clearing for the approved scope.** A separately authorized parked-Q3 trial confirms results with a reference tool. Document supported eligibility, partial outcomes and retry behavior before release.
41. **Show protected-function restrictions and handoff.** CLI help directs
    operators to an authorized tool for Login/Coding II, Security Access,
    legacy PIN/SKC and SFD. In simulation, a gateway-list or fault read
    explicitly denied for security access retains the refusal code and
    directs the operator to the same handoff. See
    [protected functions](diagnostics.md#protected-functions).
42. **Validate an approved service-reminder reset.** Verify a separately scoped oil or inspection reset and confirm the resulting value on a supported controller.
43. **Validate approved adaptation edits and restore.** Verify reads, edits and restoration, including long adaptations where supported, with preservation of original values and clear partial outcomes.
44. **Validate approved controller and subsystem coding.** Saved Auto-Scan
    [import and inspection](diagnostics.md#saved-auto-scan-import) show
    printed controller and subsystem coding as text and optional JSON v1
    metadata. Case and leading zeros are preserved, and blank or absent
    coding is omitted. [Scan comparison](diagnostics.md#compare-saved-scans)
    shows changes between two printed primary coding values when the
    known controller identity fields have no conflict. It also shows
    printed subsystem coding changes for a unique shared subsystem number
    under a compatible controller when at least one known subsystem
    identifier matches and shared known identifiers agree. Decoding,
    live reads, edits, the long-coding helper and original-value records
    remain open.
45. **Validate an approved guided calibration or relearn.** The owner chooses the supported procedure and prerequisites, and verification demonstrates completion and interruption handling.
46. **Validate an approved actuator test.** The owner chooses the actuator and controller and approves operating conditions and stop behavior before a scoped test.
47. **Evaluate later installation-list editing and transport mode.** Keep separate owner decisions and validation criteria for each operation. Document supported vehicles and confirm the resulting state for any approved trial.

### Specialist and wider vehicle coverage

48. **Prioritize specialist diagnostics by controller evidence.** The
    [Q3 inventory](q3-coverage.md#specialist-diagnostics-and-post-q3-evidence)
    records prerequisites for all four tools.
    [Saved Standard optical bus report inspection](diagnostics.md#inspect-a-saved-optical-bus-report)
    is implemented and verified on two public outputs. Other modes,
    live specialist diagnostics and verification against an equipped
    target vehicle remain open.
49. **Prioritize post-Q3 vehicle families.** The inventory records
    available evidence for K-line, dual-ECU, Crafter/LT3 and DoIP/HEX-NET.
    No family has a validated target-specific scan in this repository.
    The next vehicle and adapter await an owner selection.
50. **Validate the next read-only vehicle target.** Record coverage per chassis, controller variant, adapter and operation. Validate synthetic cases and compare approved live results with a reference tool before claiming coverage.

## Product milestones and interface order

| Milestone | Evidence or delivery |
| --- | --- |
| Establish Q3 diagnostic coverage | [Q3 evidence inventory](q3-coverage.md) and the CLI discovery fixtures. |
| Read a saved Badrax scan | The importer has covered complete and interrupted files. The [saved-file contract](diagnostics.md#saved-auto-scan-import) documents current behavior. |
| Prove live HEX-V2 access | The selected integration meets the frame-control and send-outcome requirements on an approved bench. |
| Read faults on the parked Q3 | An approved read-only CLI scan matches reference-tool outcomes within the recorded scope. |
| Deliver the interfaces | The shared Rust engine and report support the Mac desktop app, local web app and terminal UI. |
| Validate and release bulk clearing | The separately approved design passes simulation, bench and any separately authorized parked-Q3 trial before release. |

### Proposed implementation order

The CLI comes first. The Mac desktop app follows with a file picker, report
details and side-by-side comparison. Its offline workflow can start while
hardware work continues. The local web app follows desktop, with network and
authentication decisions required before phone access. The keyboard-driven
terminal UI has an open delivery date. The wider interface scope includes
measurement graphs and gauges, local preferences and app update checks.
See the [feature decision record](vcds-features.md#owner-decisions).

### Approved simulator bulk-clearing design

The [simulator design](architecture/decisions/0006-simulator-clearing-workflow.md)
defines preflight evidence, confirmation, module outcomes and interruption
handling. The [CLI clearing phase](#selected-module-clearing-and-workshop-functions)
tracks the separate implementation, bench and real-vehicle milestones.

## Feature decisions

The [feature decision record](vcds-features.md#owner-decisions) contains all
22 scope choices from 6 December 2026. Its
[desktop VCDS inventory](vcds-features.md#desktop-vcds-inventory) links
the feature families to Ross-Tech's documentation. Acceleration timing,
generic OBD-II emissions-code clearing and guided readiness procedures
are excluded. Vendor firmware, registration and licensing stay with the
vendor utilities.

## Scope and evidence rules

Ordinary scans retain the [frame-level guard](../src/guard.rs), the opt-in
extended session and the ban on broadcasts. Each write-capable operation
requires separately approved scope and transmit policy, simulation and
bench evidence as applicable, and explicit authorization for any real-car
trial. Adapter or dependency changes and wider requests, addresses or
services require an owner decision. Record hardware behavior as unverified
until observed on the relevant bench configuration or target vehicle.

Keep real VINs, fault reports and traces in the gitignored `captures/`
directory. Use synthetic data in fixtures and public examples.

[q3-platform]: https://en.wikipedia.org/wiki/Audi_Q3#First_generation_(Typ_8U;_2011)
[can-coverage]: https://www.ross-tech.com/vcds/canbus.html
[q3-modules]: https://wiki.ross-tech.com/wiki/index.php/Audi_Q3_%288U/FS%29
[hex-v2]: https://www.ross-tech.com/vcds/hex-v2.php
[ross-tech-interfaces]: https://www.ross-tech.com/vcds/interfaces.php
[ross-tech-third-party]: https://www.ross-tech.com/vag-com/faq_4.php
