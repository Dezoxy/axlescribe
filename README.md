# car-scan

[![CI](https://github.com/Dezoxy/car-scan/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Dezoxy/car-scan/actions/workflows/ci.yml)

A read-only diagnostic scan for Volkswagen group MQB cars (2013 and later:
Golf 7, Octavia 3, Leon 3, A3 8V and their siblings). It finds the control
modules a car has, reads what each one says about itself, and reads its
stored faults. It never writes to a module.

**Status: it runs against a simulated car only.** No hardware adapter is
supported yet, and nothing here has been tried on a real car.

The [roadmap](ROADMAP.md) covers the first real-car target, macOS hardware,
the desktop, terminal and local web interfaces, and fault clearing.

The [architecture docs](docs/architecture/README.md) describe the scanner,
the simulated CAN path, and the boundaries that protect diagnostic data.

```bash
cargo run -- --sim
```

An excerpt of what that prints; `...` marks lines left out:

```text
SIMULATED CAR: every value below is invented.

VIN: WVWZZZSIM00000001
Modules found by: gateway installation list

19 CAN gateway (0x710)
  part number  SIM907530A
  ...
  system       SIM GATEWAY
  data set     EV_SimGateway
  faults       none

...

01 Engine (0x7E0)
  part number  SIM906016A
  ...
  faults       2
    030100 (dec 196864, P0301-00) [active] status 0x09
    017100 (dec 94464, P0171-00) [stored] status 0x08

No answer from:
  08 Climate control (0x746)
  ...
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
| `src/main.rs` | The command line: flags and exit status |
| `src/lib.rs` | The list of modules below |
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
| `tests/cli.rs` | The built binary: flags, output streams and exit status |

The module addresses and data identifiers come from public sources
(open-source tools and published traces), not from a car of ours. Treat
them as a starting table until a real scan confirms them.

## What a scan sends

| Request | When |
|---|---|
| TesterPresent (`3E 00`) | Once per address, to learn whether a module is there |
| ReadDataByIdentifier (`22`) | For identification, and the gateway's installation list |
| ReadDTCInformation (`19 02`) | Per module that answered, for its stored faults; asked again once the extended session is open |
| DiagnosticSessionControl (`10 03`) | Only with `--extended-session`, and only on a module that refuses a read without it |
| ISO-TP flow control (`30 00 00`) | After the first frame of an answer longer than one frame, so the module sends the rest |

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

The word in brackets after a fault (`active`, `stored`, `pending`, `info`)
comes from a simple provisional rule in `src/dtc.rs`; the status byte
beside it is what the module said.

The exit status is 0 when at least one module answered and none failed
outright, 1 when nothing answered or a module answered the probe and then
gave nothing usable, and 2 for a usage error. Exit 0 does not mean every
field or fault list was read: look for `incomplete` and `faults not read`.

## Safety and disclaimer

This is an independent hobby project. It is not affiliated with, endorsed
by or supported by Volkswagen AG or any of its brands; their names appear
only to say which cars the tool is written for.

Today the tool cannot reach a car at all: it has no hardware adapter, and
`--sim` is the only mode. When that changes, remember that a diagnostic
request is a message to a control module of a vehicle. This tool sends
reads only and refuses everything else, but nothing here has been tried on
a real car, and the software comes with no warranty (see the licence).
Scan a parked car, never a moving one.

## Development

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

CI runs the same three gates on every pull request, with the compiler
version pinned in `.github/workflows/ci.yml`, and scans every commit for
secrets. [CONTRIBUTING.md](CONTRIBUTING.md) says what a change must keep
and what needs a decision first; [SECURITY.md](SECURITY.md) says how to
report a vulnerability.

Recordings from a real car (a VIN, a fault list, a CAN trace) are personal
data. Keep them in `captures/`, which git ignores, and never in a tracked
file, an issue or a pull request.

## Licence

[MIT](LICENSE). The `automotive` crate this builds on is MIT-licensed too.

The agent harness under `.claude/` is copied from the owner's private
development base. Parts of it come from an upstream project under its own
MIT licence, whose copyright notice is in `.claude/UPSTREAM-LICENSE`;
`.claude/UPSTREAM.md` records what was taken and every hand edit.
Everything else under `.claude/` is the owner's own work, under this
repository's MIT licence.
