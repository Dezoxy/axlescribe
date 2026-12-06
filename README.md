# AxleScribe

[![CI](https://github.com/Dezoxy/axlescribe/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Dezoxy/axlescribe/actions/workflows/ci.yml)

A diagnostic scan tool for Volkswagen group MQB cars (2013 and later:
Golf 7, Octavia 3, Leon 3, A3 8V and their siblings). It finds the control
modules a car has, reads what each one says about itself, and reads its
stored faults. Scans are read-only.

A separate clearing workflow changes only the in-memory fault fixtures.
See [simulated clearing](docs/diagnostics.md#clear-selected-simulated-faults).

AxleScribe runs an MQB simulation and imports, inspects and compares saved
English VCDS/Badrax Auto-Scan files. It also inspects and compares saved classic
measuring-block maps, replays saved VCDS measurement logs and inspects saved
Standard optical bus diagnostic reports. Live vehicle scanning is planned.
File commands run offline and may display vehicle identifiers.

Read a saved report as text or versioned JSON:

```bash
cargo run --locked -- import tests/fixtures/sim-autoscan.txt
cargo run --locked -- import --json tests/fixtures/sim-autoscan.txt
```

List observed controllers or inspect one by address. Add `--json` for the
full controller records in a versioned result.

```bash
cargo run --locked -- inspect tests/fixtures/sim-autoscan.txt
cargo run --locked -- inspect --json tests/fixtures/sim-autoscan.txt 01
```

Compare an earlier and a later scan. Add `--json` for script output.

```bash
cargo run --locked -- compare tests/fixtures/sim-autoscan.txt tests/fixtures/sim-followup.txt
```

Add `--output <PATH>` to any of these three commands to save the same text
or JSON to a new file. See the [local export examples](docs/diagnostics.md#save-and-copy-local-reports).

Inspect the groups and readings in a saved classic VCDS block map:

```bash
cargo run --locked -- inspect-block-map tests/fixtures/sim-classic-block-map.csv
```

Use `--json` for the ordered field/type pairs and `--output <PATH>` to
save the result. See the [block-map format](docs/diagnostics.md#inspect-a-classic-measuring-block-map).

Compare two saved classic maps by supplying the earlier capture first.

```bash
cargo run --locked -- compare-block-maps before.csv after.csv
```

See [classic map comparison](docs/diagnostics.md#compare-classic-measuring-block-maps)
for how the command handles duplicate groups and partial files.

Replay saved named readings or legacy Group A/B/C measuring-block logs
in timestamp order. Each recording section keeps its own timeline.

```bash
cargo run --locked -- replay-log tests/fixtures/sim-measurement-log.csv
cargo run --locked -- replay-log tests/fixtures/sim-legacy-measurements.csv
```

Add `--json` for script output or `--output <PATH>` to save a new file.
See the [replay format](docs/diagnostics.md#replay-a-saved-measurement-log).

Record a deterministic synthetic session to a new CSV and replay it.

```bash
cargo run --locked -- --sim --record-log sim-session.csv
cargo run --locked -- replay-log sim-session.csv --json
```

The CSV labels the signals `SIM` and includes virtual timestamps, units,
and a timed missing sample. See [simulated recording](docs/diagnostics.md#record-a-simulated-measurement-log).

Look up a chassis selector in a local scan-profile file. The inspector
prints matching rows and their entries in file order.

```bash
cargo run --locked -- inspect-profile tests/fixtures/sim-scan-profiles.txt 8U
```

See [profile inspection](docs/diagnostics.md#inspect-a-scan-profile) for
the owner's Q3 file locations and export options.

Create a printable workshop report from one saved scan, then open the HTML
file in a browser and choose Print. The preview can include your workshop
name from [local preferences](docs/diagnostics.md#print-a-workshop-report).

```bash
cargo run --locked -- preview tests/fixtures/sim-autoscan.txt --output report.html
```

Run the simulated scanner:

```bash
cargo run --locked --bin axlescribe -- --sim
```

In the simulator, list the gateway's installed modules or read just the
engine at logical address `01`. Both commands accept `--json`.

```bash
cargo run --locked -- --sim --list-modules
cargo run --locked -- --sim --module 01 --json
cargo run --locked -- --sim --module 01 --supported-codes
```

Benchmark ten direct reads of the synthetic engine using default timings.
Add `--json` for the versioned result.

```bash
cargo run --locked -- --sim --benchmark
```

The [benchmark reference](docs/diagnostics.md#benchmark-the-simulated-engine)
explains the reported timings and exit status.

An excerpt of the full `--sim` text report follows. `...` marks omitted lines.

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

With the HEX-V2 disconnected from the vehicle, check its USB device
descriptor on macOS:

```bash
cargo run --locked -- probe-hex-usb
```

See the [USB probe contract](docs/diagnostics.md#probe-the-hex-v2-usb-descriptor).

## What exists

| Capability | State |
|---|---|
| Module discovery from the gateway's installation list, with a sweep of known addresses as the fallback | Implemented, tested against the simulation |
| Gateway inventory and direct read of one logical module address | Implemented in the MQB simulator. [Module selection](docs/diagnostics.md#select-a-simulated-module) |
| Direct-read benchmark | Ten guarded synthetic engine reads with default timings. [Simulator benchmark](docs/diagnostics.md#benchmark-the-simulated-engine) |
| Identification: part number, software and hardware versions, system name, data set name, VIN | Implemented, tested against the simulation |
| Stored faults with their status | Implemented, tested against the simulation |
| The car | Simulated: five invented modules in `src/sim.rs` |
| Native HEX-V2 USB descriptor probe | macOS only. [USB probe contract](docs/diagnostics.md#probe-the-hex-v2-usb-descriptor) |
| Live vehicle scanning through an adapter | Planned |
| Saved HEX-V2 USB traces | `inspect-hex-trace USB-Trace.log` shows host USB events and the elapsed time between input callbacks. [Trace format](docs/diagnostics.md#inspect-a-saved-hex-v2-usb-trace) |
| Fault descriptions and freeze frames | Available when printed in a saved Auto-Scan. The simulator reports codes and status. [Fault details](docs/diagnostics.md#saved-auto-scan-import) |
| Saved English Auto-Scan import | Implemented, tested with synthetic reports and privately verified on a saved Q3 export |
| Saved controller inspection | List observed controllers or show the available details for one address. Privately verified on two saved Q3 exports |
| Saved scan comparison | Compare controller reads, gateway status, reported faults and printed coding for controllers and eligible numbered subsystems across two English exports. [Comparison rules](docs/diagnostics.md#compare-saved-scans) |
| Saved classic measuring-block maps | Inspect or compare English classic CSV maps offline |
| Saved Standard optical bus diagnostics | Inspect the printed MOST controller labels and electrical and optical outcomes. [Optical report format](docs/diagnostics.md#inspect-a-saved-optical-bus-report) |
| JSON output | Versioned diagnostic report for import and simulation, and versioned inspection and comparison results |
| Saved coding | Import and inspect display the printed coding for a controller and its numbered subsystems. |
| Selected fault clearing | Simulated Engine and Central Electrics only, with confirmed selection, guarded readback and a local run journal |
| Live fault clearing, coding changes and adaptation changes | Planned workshop functions |

## Documentation

See the [docs index](docs/README.md) for the full reading list.

- [Diagnostic reference](docs/diagnostics.md) covers what the scan sends,
  how to read the report and where the scanner is implemented.
- [Architecture](docs/architecture/README.md) covers the current scanner,
  simulated CAN path and diagnostic data boundaries.
- [Roadmap](docs/roadmap.md) covers the first real-car target, macOS hardware,
  the desktop, terminal and local web interfaces, and fault clearing.

## Safety and disclaimer

This is an independent hobby project. It is not affiliated with, endorsed
by or supported by Volkswagen AG or any of its brands; their names appear
only to say which cars the tool is written for.

The CLI processes saved files and runs a simulation offline. The macOS USB
probe only reads a standard USB device descriptor. Live vehicle scanning
remains planned. The software comes with no warranty (see the licence).
Scan a parked car, never a moving one.

## Development

[AGENTS.md](AGENTS.md#roadmap-workflow) describes how Codex advances the
roadmap, delegates to Sol workers and consults the Astra advisor.

```bash
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

CI runs these checks on Linux on every pull request, with the compiler
version pinned in `.github/workflows/ci.yml`. It also runs the test suite on
macOS, requires at least 90% source line coverage, scans commits for secrets,
and lints the Actions workflows. [CONTRIBUTING.md](CONTRIBUTING.md) covers
contribution and approval rules. [SECURITY.md](SECURITY.md) explains how to
report a vulnerability.

Recordings from a real car (a VIN, a fault list, a CAN trace) are personal
data. Keep them in `captures/`, which git ignores, and never in a tracked
file, an issue or a pull request.

## Licence

[MIT](LICENSE). The `automotive` crate this builds on is MIT-licensed too.

The build-fix, CLI contract and coverage-gap workflows adapt material from
ECC (`affaan-m/ECC`) via development-base at revision `9593106`. See the
[upstream MIT notice](LICENSES/ECC-MIT.txt) for that material.
