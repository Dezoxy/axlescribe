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

| Milestone | Done when |
| --- | --- |
| **1. Establish Q3 diagnostic coverage** | Review the sibling project evidence below. Record the source for each controller identity, address and protocol, and mark unknowns. Exercise successful and interrupted gateway discovery with synthetic fixtures. Report unsupported and unread modules explicitly. |
| **2a. Read a saved Badrax scan in the CLI** | Accept an exported Auto-Scan file by path and print its source, identified controllers, reported faults and unread results. Verify complete and interrupted reports offline with synthetic fixtures. Document whether the installed pack offers a supported interface for requesting a live read. |
| **2b. Prove live HEX-V2 access from AxleScribe** | Establish how the selected integration lets AxleScribe enforce its frame guard. On an approved bench, verify one read request and response, disconnect handling, and whether the cable can distinguish an unconfirmed send from a confirmed send with no reply. |
| **3. Read faults on the parked Q3** | Run a separately approved, narrowly scoped read-only scan. Compare module identification and DTCs with a reference tool. The scan reports refused, unread and unsupported results explicitly. |
| **4. Deliver the interfaces** | The desktop app, terminal UI and local web app each use the same Rust scan engine and report. Start in simulation, then validate each interface against the supported read-only workflow. |
| **5. Validate and release bulk clearing** | After the owner approves a separate clearing design, test the operation against simulation and a bench before any approved trial on the parked Q3. The operator can select multiple eligible modules and see the outcome for each one. |

## Feature decisions

The owner selected the following scope on 6 December 2026. The
[feature decision record](vcds-features.md#owner-decisions) includes all
22 answers and the [desktop VCDS inventory](vcds-features.md#desktop-vcds-inventory)
links each feature family to Ross-Tech's documentation.

| Work area | Planned scope |
| --- | --- |
| Offline reports (start with milestone 2a) | Open Badrax exports, save, copy, print and compare scans locally. Support workshop identity and branded reports. A comparison keeps unread controllers distinct from fault-free ones. |
| Read-only diagnostics (build on milestones 2b and 3) | Select an installed module or enter its address. Show advanced identification, DTC descriptions, status, freeze frames and supported codes. Add generic OBD-II readings and readiness. Read service intervals and export controller channel maps. |
| Measurements and logging | Support named values, measuring blocks and legacy single readings. Record CSV, graph measurements, display gauges, replay logs and enable high-rate sampling where supported. |
| Workshop operations | Plan service-reminder resets, adaptation edits and restore, short and long coding with a helper, subsystem coding, later gateway-list editing, selected guided calibrations and actuator tests, and later transport mode. Keep ordinary scans behind the existing read-only guard. Scope and validate each write-capable operation separately. |
| Specialist tools and compatibility | Track MOST optical-bus diagnostics, battery history, EDC15/16 mileage and the legacy TDI timing graph by compatible controller. After the Q3, prioritize K-line, dual-ECU, Crafter/LT3 and DoIP/HEX-NET coverage using vehicle evidence. |
| Adapter and app tools | Provide connection testing, available voltage and version details, local debug export, benchmarking, expert protocol timing controls, local preferences and app update checks. |

**Excluded features** are acceleration timing, generic OBD-II emissions-code
clearing and guided readiness procedures. Milestone 5 still covers clearing faults on
selected VW modules. Show protected-function restrictions and hand off to an
authorized tool. Vendor firmware, registration and licensing stay with the
vendor utilities.

## Evidence from the sibling VCDS project

The [Q3 coverage inventory](q3-coverage.md) matches the saved scan to the
installed VCDS filenames and records successful, partial and interrupted
discovery. Milestone 1 is in progress. The next evidence needed is the
Q3 gateway-list format and per-controller addressing for a synthetic
read-only fixture.

Beyond the Q3, the goal is read-only coverage across the cars VCDS can
scan. Track support per chassis, controller variant, adapter and operation.
The English catalog has been copied and verified in the owner's worktree.
The inventory records its scope, the rights still to establish for app use
and redistribution, and the limits of the HEX-V2.

## Badrax pack and HEX-V2 on the Mac

The sibling project records a completed Q3 scan with the installed Badrax
VCDS v1.6 app and this cable. On session close, the pack exports its scans
under `Documents/VCDS Logs`. That gives AxleScribe a file it can read while
the cable is disconnected. The [Q3 coverage inventory](q3-coverage.md)
records which controllers appeared in complete and interrupted scans.

The CLI now accepts a saved English Auto-Scan by path. Synthetic tests cover
complete and interrupted reports, and the importer was checked privately
against an exported Q3 scan.
Support means showing the report source, identified controllers and any
unread results, including the case where discovery ended before the first
controller section. This workflow uses the owner's existing installation.

Ross-Tech supports the HEX-V2 with Windows VCDS over USB. It enumerates as
a USB HID device and lacks generic serial pass-through. Ross-Tech excludes
third-party software support, and its public documentation does not specify
a macOS live-read API, per-frame controls, or CAN transmit confirmation.
[HEX-V2 specifications][hex-v2] · [Interface comparison][ross-tech-interfaces] ·
[Third-party software FAQ][ross-tech-third-party]

The installed Badrax pack's export demonstrates file exchange. A documented
live interface for the pack, including control before each frame is sent and
the ability to distinguish an unconfirmed send from a confirmed send with no
reply, remains unverified.

## Rust layers and CLI delivery

The owner selected one Cargo package with a Rust library and a thin CLI.
The file importer and simulated scan engine are independent sources. Both
can supply a versioned diagnostic report to future desktop and web views.
The CLI reads one saved file for import or two for comparison. It keeps
the reports in memory and prints text or JSON with available identifiers.

| Stage | Result and next evidence |
| --- | --- |
| Saved report import | Implemented in the CLI. Read English UTF-8 or Windows-1252 reports, preserve unread results, fault status and freeze frames, and expose schema version 1. See the [CLI contract](diagnostics.md#saved-auto-scan-import). |
| Compare reports | Implemented in the CLI. Match vehicle and controller identity, compare gateway and fault status, and preserve unknown results. See the [comparison contract](diagnostics.md#compare-saved-scans). |
| Inspect saved controllers | Planned next for the offline CLI. Use `axlescribe inspect <FILE>` to list controllers and `axlescribe inspect <FILE> <ADDRESS>` to show one controller's details. |
| Live transport | Whether the installed pack offers a supported live-read interface remains open under milestone 2a. Milestone 2b verifies frame control and transmit outcomes for the selected integration on an approved bench. |
| Desktop and web | Reuse the Rust report and comparison logic. Pick UI frameworks at the corresponding milestones. |

Controller inspection must distinguish a requested address that appears only
in the scan plan from one absent from the file. Both outcomes must be distinct
in text and JSON and exit with status 1. A gateway-only entry shows unread
faults. When the requested controller has an observation in an incomplete
file, return the available evidence and source warnings with exit status 1.

## Proposed implementation order

1. **CLI first.** The CLI runs a simulated scan, imports a saved Badrax
   report and compares two saved scans locally. An interrupted scan
   preserves unknown fault results. The live milestones use the CLI for
   approved HEX-V2 bench checks and the first read-only Q3 scan.
2. **Mac desktop UI next.** Add a file picker, controller and fault details,
   and a side-by-side comparison using the same Rust report data. The
   desktop workflow can start with saved files while hardware work continues.
3. **Local web UI after desktop.** Reuse the report and comparison logic
   for browser access on the Mac. Decide the network and authentication
   boundary before enabling access from a phone.

The interactive terminal UI remains a planned keyboard-driven view of the
same results. Its delivery date is open. The first CLI milestone needs
only command arguments and text output.

## Bulk clearing design to approve

- Proposed meaning of one action. The operator selects eligible modules
  from a fresh scan and confirms the list once. The engine executes a
  separately validated operation per selected module.
- Preserve a local pre-clear report. Show each module's outcome and read
  back faults to verify what remains. Surface timeouts and partial success
  explicitly, and require a new confirmation before retrying an uncertain
  or interrupted operation.
- Proposed initial eligibility. Keep brakes, steering and airbags read-only
  until the owner explicitly approves a supported policy for them. The
  final eligibility rules and confirmation flow are open decisions.
- [The current scan guard](../src/guard.rs) remains the contract for ordinary
  scans. A clearing implementation requires a separately approved change
  to the transmit policy, with its own tests and authorization for any
  real-car trial.

Keep real VINs, fault reports and traces in the gitignored `captures/`
directory. Use synthetic data in fixtures and public examples.

[q3-platform]: https://en.wikipedia.org/wiki/Audi_Q3#First_generation_(Typ_8U;_2011)
[can-coverage]: https://www.ross-tech.com/vcds/canbus.html
[q3-modules]: https://wiki.ross-tech.com/wiki/index.php/Audi_Q3_%288U/FS%29
[hex-v2]: https://www.ross-tech.com/vcds/hex-v2.php
[ross-tech-interfaces]: https://www.ross-tech.com/vcds/interfaces.php
[ross-tech-third-party]: https://www.ross-tech.com/vag-com/faq_4.php
