# car-scan

A read-only diagnostic scan for Volkswagen group MQB cars (2013 and later:
Golf 7, Octavia 3, Leon 3, A3 8V and their siblings). It finds the control
modules a car has, reads what each one says about itself, and reads its
stored faults. It never writes to a module.

**Status: it runs against a simulated car only.** No hardware adapter is
supported yet, and nothing here has been tried on a real car.

```bash
cargo run -- --sim
```

```text
19 CAN gateway (0x710)
  part number  SIM907530A
  system       SIM GATEWAY
  faults       none

01 Engine (0x7E0)
  part number  SIM906016A
  faults       2
    030100 (dec 196864, P0301-00) [active] status 0x09
```

## What exists

| Capability | State |
|---|---|
| Module discovery from the gateway's installation list, with a sweep of known addresses as the fallback | Implemented, tested against the simulation |
| Identification: part number, software and hardware versions, system name, data set name, VIN | Implemented, tested against the simulation |
| Stored faults with their status | Implemented, tested against the simulation |
| The car | Simulated: five invented modules in `src/sim.rs` |
| A USB CAN adapter | Not started |
| Fault text ("what does 9453074 mean") | Not started; needs a catalogue per module |
| JSON output | Not started |
| Coding, adaptation, clearing faults, anything that writes | Out of scope |

## How it works

The car's diagnostic port ends at a gateway module, which passes requests
on to the other modules. A request is a few bytes of UDS (ISO 14229),
carried in ISO-TP (ISO 15765-2), which splits longer messages over several
CAN frames. Both layers come from the
[`automotive`](https://crates.io/crates/automotive) crate; this project
adds what is specific to Volkswagen and the scan itself.

| File | What it holds |
|---|---|
| `src/scan.rs` | The scan and the text report |
| `src/guard.rs` | The read-only guard: the only frames the scan may transmit |
| `src/modules.rs` | Which CAN identifier each module listens and answers on |
| `src/ident.rs` | The identification data a module is asked for |
| `src/dtc.rs` | Fault records and their status flags |
| `src/sim.rs` | The simulated modules |
| `src/vbus.rs` | An in-process CAN bus that connects the scan to the simulation |
| `tests/sim_scan.rs` | End-to-end tests: the real scan against the simulated car |
| `tests/readonly.rs` | Records every frame a scan transmits and checks each is a read |
| `tests/misbehaving.rs` | Modules that refuse, answer badly or go quiet |

The module addresses and data identifiers come from public sources
(open-source tools and published traces), not from a car of ours. Treat
them as a starting table until a real scan confirms them.

## What a scan sends

| Request | When |
|---|---|
| TesterPresent (`3E 00`) | Once per address, to learn whether a module is there |
| ReadDataByIdentifier (`22`) | For identification, and the gateway's installation list |
| ReadDTCInformation (`19 02`) | Once per module, for its stored faults |
| DiagnosticSessionControl (`10 03`) | Only with `--extended-session`, and only on a module that refuses a read without it |

The extended session is workshop mode. Some modules reduce function in it,
so it is off by default and must never be used on a moving car.

This table is enforced, not only described: every frame of a scan passes
`src/guard.rs`, which refuses anything else and stops the scan. A module
is addressed one at a time; nothing is sent to a broadcast address.

## Reading the report

| Section | Meaning |
|---|---|
| A module with its fields | It answered. A missing field was refused or is empty |
| `incomplete` | Reading stopped at that identifier; later ones were not asked |
| `faults not read (...)` | The fault list is unknown, which is not the same as "none" |
| `No answer from` | Asked, no answer in time: not fitted, or not reachable by this tool |
| `Answered at first, then nothing usable` | The module is there and the scan of it failed |

The exit status is 0 after a scan to rely on, 1 when nothing answered or a
module broke off, and 2 for a usage error.

## Development

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Recordings from a real car (a VIN, a fault list, a CAN trace) are personal
data. Keep them in `captures/`, which git ignores, and never in a tracked
file.

## Licence

None chosen yet. The `automotive` crate this builds on is MIT-licensed.
The agent harness under `.claude/` is copied from the owner's development
base; its provenance and licence are in `.claude/UPSTREAM.md`.
