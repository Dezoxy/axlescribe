# Diagnostic reference

The current CLI scans a simulated MQB car. For the quick start and capability
status, see the [repository README](../README.md).

## How it works

The car's diagnostic port ends at a gateway module, which passes requests
on to the other modules. A request is a few bytes of UDS (ISO 14229),
carried in ISO-TP (ISO 15765-2), which splits longer messages over several
CAN frames. Both layers come from the
[`automotive`](https://crates.io/crates/automotive) crate. This project
adds what is specific to Volkswagen and the scan itself.

The module addresses and data identifiers come from public sources,
including open-source tools and published traces. Treat them as a starting
table until a real scan confirms them.

## What a scan sends

| Request | When |
|---|---|
| TesterPresent (`3E 00`) | Once per address, to learn whether a module is there |
| ReadDataByIdentifier (`22`) | For identification, and the gateway's installation list |
| ReadDTCInformation (`19 02`) | Per module that answered, for its stored faults. Asked again once the extended session is open |
| DiagnosticSessionControl (`10 03`) | Only with `--extended-session`, and only on a module that refuses a read without it |
| ISO-TP flow control (`30 00 00`) | After the first frame of an answer longer than one frame, so the module sends the rest |

The extended session is workshop mode. Some modules reduce function in it,
so it is off by default and must never be used on a moving car.

Every frame of a scan passes [the frame guard](../src/guard.rs), which
refuses anything outside the allowlist and stops the scan. The scan addresses
one module at a time and sends nothing to a broadcast address.

## Reading the report

| Section | Meaning |
|---|---|
| A module with its fields | It answered. A missing field was refused or is empty |
| `incomplete` | Reading stopped at that identifier. Later ones were not asked |
| `faults not read (...)` | The fault list is unknown |
| `No answer from` | Asked, no answer in time. The module may be absent or unreachable |
| `Answered at first, then nothing usable` | The module is there and the scan of it failed |

The word in brackets after a fault (`active`, `stored`, `pending`, `info`)
comes from a simple provisional rule in [the DTC parser](../src/dtc.rs).
The status byte beside it is what the module said.

The exit status is 0 when at least one module answered and none failed
outright, 1 when nothing answered or a module answered the probe and then
gave nothing usable, and 2 for a usage error. A scan that exits 0 can still
report `incomplete` fields or `faults not read`.

## Source layout

| File | What it holds |
|---|---|
| [src/main.rs](../src/main.rs) | The command line, flags and exit status |
| [src/lib.rs](../src/lib.rs) | The crate's module declarations |
| [src/scan.rs](../src/scan.rs) | The scan and the text report |
| [src/guard.rs](../src/guard.rs) | The read-only frame guard |
| [src/modules.rs](../src/modules.rs) | The CAN identifiers each module listens and answers on |
| [src/ident.rs](../src/ident.rs) | The identification data a module is asked for |
| [src/dtc.rs](../src/dtc.rs) | Fault records and their status flags |
| [src/sim.rs](../src/sim.rs) | The simulated modules |
| [src/vbus.rs](../src/vbus.rs) | An in-process CAN bus that connects the scan to the simulation |
| [tests/sim_scan.rs](../tests/sim_scan.rs) | End-to-end tests of the scanner against the simulated car |
| [tests/readonly.rs](../tests/readonly.rs) | Records the scan's outgoing frames and checks them against the allowed requests |
| [tests/misbehaving.rs](../tests/misbehaving.rs) | Modules that refuse, answer badly or go quiet |
| [tests/cli.rs](../tests/cli.rs) | The built binary, flags, output streams and exit status |
