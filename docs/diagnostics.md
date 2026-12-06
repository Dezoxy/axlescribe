# Diagnostic reference

The CLI imports, inspects and compares saved English Auto-Scans and scans a
simulated MQB car. See the [repository README](../README.md) for the quick
start and capability status.

## Saved Auto-Scan import

Run `axlescribe import <FILE>` for text or `axlescribe import --json <FILE>`
for JSON. Use `--` before a filename beginning with a dash. The command
reads one English VCDS/Badrax text report up to 16 MiB, in UTF-8 (optional
BOM) or Windows-1252 with LF or CRLF line endings. It prints available VIN,
license plate and controller serials. By default it writes results to stdout
and errors to stderr. It creates no scan history or copy of the input.

JSON schema version 1 has `schema_version`, `source`, `vin`, `license_plate`,
`chassis`, `planned_addresses`, `complete`, `warnings` and `controllers`.
The source is `vcds_auto_scan` or `simulation`. Imported controllers have
logical addresses and optional gateway status. CAN IDs are null in imports.
The primary controller's software part number, hardware number, component
and ASAM dataset remain in `identification`, with the ASAM text in
`identification.odx_name`. The primary serial stays in `serial_number`.

When available, `saved_identification` carries the primary controller's
`label`, `rod`, `revision` and `coding`, plus `subsystems` in report order.
Each subsystem has a printed `number` (a string that retains leading zeros)
and may include `part_number`, `hardware_number`, `component`, `revision`,
`serial_number`, `asam_dataset`, `label`, `rod` and `coding`. An omitted
field means the parser found no value. Explicit marker text in these
fields is retained as printed. JSON omits absent saved fields, empty
subsystem lists and the whole `saved_identification` object when it has
no fields.

Import and detailed inspection show nonblank `Coding:` values under the
controller or numbered subsystem that printed them. They retain the
original case, leading zeros and printed placeholders. Blank or absent
coding is omitted. Coding printed in a freeze frame remains fault detail.

Detailed text places the saved fields and numbered subsystem blocks before
the fault section, including when faults are unread.
Fault state is `unknown`, `partial` (with the records available) or `read`
(an empty list means the controller explicitly reported no faults).
Each record retains its printed code, optional SAE code, description,
detail lines and reported status. Freeze frames preserve ordered name/value
fields, duplicate names and original units. Vendor status text and bits
remain in their source representation.

A freeze-frame line with no field label prints on its own. In JSON, the
entry has an empty `name` and the reading in `value`. To see an example
with two freeze frames for one fault, inspect the synthetic engine scan:

```bash
axlescribe inspect tests/fixtures/sim-autoscan.txt 01
```

For an import, exit 0 means the file has an end marker and every detailed
controller section has a consistent fault result. Listed-only controllers
may still be unread. Exit 1 means an incomplete report (still printed),
or invalid/unreadable input (error on stderr). If a controller section
repeats, its first section supplies the available observations and its fault
list remains incomplete. Exit 2 means invalid usage.
A complete report may contain faults. `--sim --json` uses the same schema
with available wire IDs. See [scan exit status](#reading-the-report) for
simulated scan outcomes.

## Clear selected simulated faults

```bash
axlescribe --sim --clear-selected 01,09 --run-dir ./sim-clear-01-09
```

Select Engine (`01`), Central Electrics (`09`) or both, once each, in the
order to process. The clearing options accept only `--sim`, the comma
list and the path to a new run directory. Review each printed address,
software and hardware part number, fault code and status. At the prompt,
type `SIM 01 09` and press Enter for the example above. The phrase follows
the selected order. A mismatch or end of input cancels the run before any
fixture changes.

A successful preflight reads the complete selection through the existing
frame guard. It creates the run directory exclusively in an existing
parent and synchronizes its `pre-clear.json` snapshot and `journal.jsonl`
before offering confirmation. On Unix the requested modes are `0700` for
the directory and `0600` for the files. An occupied path is refused.
After confirmation, the CLI rereads the full selection and stops if any
identity or visible fault evidence has changed.

The simulator processes the confirmed controllers in order. It records
intent before each action, rechecks the exact evidence against the fixture,
changes the matching records in memory, then records the action outcome and
guarded readback. The status mask is `0xAE`, so faults outside that mask and
unselected modules are preserved. A verified result requires a confirmed
action and a matching readback with no faults under that mask. On refusal,
ambiguous evidence, failed readback, remaining faults or a storage error,
the command stops before attempting any later controller.

A fully verified run exits 0. Cancellation, an incomplete result or an
operational error exits 1. Invalid arguments exit 2. The prompt and error
messages use stderr. When a run report can be read, it prints to stdout.
Each invocation creates a fresh virtual car. This workflow sends guarded
read requests and performs no clear operation on a vehicle or CAN adapter.

### Inspect a simulated clearing run

```bash
axlescribe inspect-clear-run ./sim-clear-01-09 --json
```

Inspection requires a readable, valid `pre-clear.json`. If it is lost
or damaged, the command exits 1 before interpreting the journal.
Inspection reads the saved snapshot and the valid journal prefix. It
reports action and verification separately. Action is `not_attempted`,
`confirmed`, `refused` or `uncertain`. Verification is `empty`,
`faults_remain`, `evidence_mismatch` or `unknown`. An intent without a
recorded action outcome remains uncertain. A confirmed action with missing
or failed readback has unknown verification. A damaged or missing journal
can leave further progress uncertain. Prior verified evidence remains
available when it can be recovered.

Text is the default. JSON v1 identifies the source as `simulation` and
includes the saved selection, pre-clear evidence, action and verification
by module, available readback, stop reason and journal warnings.
`--output` saves the result to a new file. Inspection exits 0 for a fully
verified run, 1 for an incomplete run or an operational error, and 2 for
invalid arguments. Inspection never resumes a run. A new run requires
fresh preflight and confirmation in a new directory.

## Inspect a scan profile

```bash
axlescribe inspect-profile tests/fixtures/sim-scan-profiles.txt 8U
axlescribe inspect-profile --json --output profile.json tests/fixtures/sim-scan-profiles.txt 8U
```

Pass one local `AutoScan.txt` or `MyAutoScan.txt` and an alphanumeric
chassis selector. Lookup is case-insensitive. The inspector preserves
every matching row, its source line and the order of its entries. A
profile defines a scan plan. Use a saved Auto-Scan to see the observations
from an actual run.

On the owner's Mac, the shared data directory is available from any
linked checkout:

```bash
profile_dir=$(git config --local --get axlescribe.vcdsData)
axlescribe inspect-profile "$profile_dir/DS356.3-English/AutoScan.txt" 8U
axlescribe inspect-profile "$profile_dir/MyAutoScan.txt" 8UM
```

JSON v1 uses source `vcds_scan_profiles`. The report contains the
requested `selector`, `outcome` (`found` or `not_found`), parser
`complete` status, `warnings` and `matches`. Each match contains its
one-based `line`, original `code`, `description` and literal `entries`.
The factory Q3 selector `8U` yields `["00"]`. The custom `8UM` profile
has 27 candidate entries. The reader preserves `00` wherever it occurs.

Blank lines and semicolon comment lines are allowed. A complete match
exits 0. No match or a partial file with malformed rows exits 1 with a
structured result. An unreadable or unrecognized file exits 1 with a
diagnostic on stderr. Invalid arguments exit 2. `--output` saves a
structured result to a new file using the existing no-clobber export.

## Replay a saved measurement log

```bash
axlescribe replay-log tests/fixtures/sim-measurement-log.csv
axlescribe replay-log tests/fixtures/sim-legacy-measurements.csv
axlescribe replay-log --json --output replay.json tests/fixtures/sim-measurement-log.csv
```

Replay reads saved English VCDS Advanced Measuring Values CSVs and
legacy Group A/B/C measuring-block CSVs offline. It accepts UTF-8 or
Windows-1252 files up to 16 MiB. It emits the result
immediately. Each recording section has its own signal definitions and
elapsed clock. Sections stay in file order. Within a section, a reading's
own timestamp determines its place. Equal times retain source row order,
then signal order. The Marker column belongs to the source row.

JSON v1 uses source `vcds_measurement_log`. Each entry in `sections`
has a `signals` list with each signal's name and optional unit. Named
signals carry `id` from the location header. Legacy signals carry the
printed numeric `group` as a string, preserving leading zeros, and a
one-based `field` position from 1 to 4. All four fields share the
group's timestamp. The parser joins printed name and qualifier cells,
including qualifiers on the TIME row, and skips groups marked
`Not Running`.

Each entry in `readings` has the one-based `signal` position, source `row`,
printed `time` in seconds and printed `value`. A missing value at a
valid time appears as JSON null. Observations without a usable time
appear under `untimed` with their row and signal. `markers` retain the
source row for each marker.

The CLI exits 0 for a complete parse. A recoverable malformed record
produces warnings and exit 1, with usable observations still printed or
saved. Unrecognized or unreadable files produce an error on stderr.
Incorrect usage exits 2. `--output` refuses an occupied destination.

The legacy layout was checked against two public ECUxPlot samples with
[two active groups](https://github.com/nyetwurk/ecuxplot/blob/134f5392bde646938b66f5f41fe04f09e0034e92/test-data/vcds-002-031.csv)
and [three active groups](https://github.com/nyetwurk/ecuxplot/blob/134f5392bde646938b66f5f41fe04f09e0034e92/test-data/vcds-003-020-026.csv).
Legacy single-reading formats remain unverified.

## Record a simulated measurement log

```bash
axlescribe --sim --record-log sim-session.csv
axlescribe replay-log sim-session.csv --json
```

The recorder generates one deterministic session from synthetic
observations. Its CSV follows the named [measurement replay format](#replay-a-saved-measurement-log)
and labels both signals `SIM`. Each signal has its own virtual elapsed
timestamps in seconds and a unit. One coolant sample keeps its timestamp
with an empty value, which replay represents as JSON null. The command
generates the session offline without starting the simulated CAN bus.

Supply a new destination in an existing directory. The recorder stages
the CSV and publishes it to that path only after the write succeeds.
It refuses occupied destinations, including links. Exit 0 means the CSV
was saved and stdout is empty. Output errors exit 1 with a message on
stderr. The recorder requires `--sim` and accepts only its destination
path, so combinations with JSON output or scan options exit 2. Add
`--json` to `replay-log` to obtain the versioned report.

## Inspect a saved optical bus report

```bash
axlescribe inspect-optical-report tests/fixtures/sim-optical-report.txt
axlescribe inspect-optical-report --json --output optical.json tests/fixtures/sim-optical-report.txt
```

The command reads a saved English VCDS Standard optical bus diagnostic
report offline. The input must contain the Standard mode title and the
`Controller`, `Electrical` and `Optical` headings. Rows use tabs or padded
spaces between columns. The parser preserves controller labels, including
printed address prefixes such as `07-`, and the two printed outcomes in
report order. It reads optional control module part number and component
version from the preamble.

JSON v1 uses source `vcds_optical_bus_report`. It includes `mode`,
`controller_part_number` and `component_version`, with null for missing
metadata. Each entry in `rows` contains `controller`, `electrical` and
`optical` strings. The `complete` flag describes parse completeness. An
`ERROR` printed by VCDS is a valid observation, so it can appear in a
complete report and the command can exit 0.

Malformed rows produce line-numbered warnings and exit 1. Usable rows
still appear in the output. If the file contains additional optical
tables, the parser keeps the first table and reports a warning. A missing
title or table heading, unreadable file or unsupported mode such as
3dB Attenuation produces an error on stderr. Incorrect usage exits 2.
`--output` writes text or JSON to a new file and refuses an occupied
destination.

The results describe a saved MOST diagnostic test. Live optical bus
diagnostics and verification on an equipped target vehicle remain open.
Two public Standard outputs were checked row by row against CLI JSON.
They show [numbered labels in an A4 B8 report][optical-numbered] and
[unnumbered labels in an A6 C7 report][optical-unnumbered].

[optical-numbered]: https://forums.ross-tech.com/index.php?threads/37759/
[optical-unnumbered]: https://forums.ross-tech.com/index.php?threads/19507/

## Probe the HEX-V2 USB descriptor

```bash
axlescribe probe-hex-usb
```

On macOS, with the cable disconnected from the vehicle, the command looks
for exactly one USB device with vendor and product ID `0483:a0cb`. It
requests the standard USB device descriptor via `GET_DESCRIPTOR(Device)`
and validates the returned descriptor. It prints the VID, PID, USB device
release number (`bcdDevice`) and number of configurations as text. It
issues no serial-number query, HID report request or CAN traffic.

- Exit 0 means the command validated the descriptor and printed it to stdout.
- Exit 1 means the platform is unsupported, the match is absent or ambiguous,
  the OS operation failed or the descriptor is invalid. The diagnostic goes
  to stderr.
- Exit 2 means invalid usage. This command accepts no options or arguments.

A successful probe establishes access to the matching USB descriptor.
Live scanning still requires an approved transport with frame control
and CAN transmit confirmation.

## Inspect a saved HEX-V2 USB trace

```bash
axlescribe inspect-hex-trace USB-Trace.log
axlescribe inspect-hex-trace USB-Trace.log --json --output trace.json
```

To try it without a private capture, use `tests/fixtures/sim-hex-trace.txt`.

The input is a saved Wine log from the Badrax HEX-V2 trace build. The
reader accepts the archive's Wine prefix
`seconds.mmm:thread:trace:badraxusb:function`. It reports opens,
removals, inputs, outputs, feature reads and feature writes in file order.
The whole-file summary counts each kind, nonzero native result codes and
input reports Wine could not queue. A successful output is a host USB
completion. A queued input reached Wine's queue. The trace cannot
establish which CAN frames reached the vehicle or which ECU replied.

JSON v1 uses source `wine_badraxusb_trace`. Each entry in `events` has a
one-based `line`, a Wine `timestamp_ms`, a `kind` and the metadata recorded
for that operation. Result codes are unsigned integers in JSON and
hexadecimal in text. The reader omits unrelated Wine messages and never
copies arbitrary log lines into a report.

`input_gap_ms` is the elapsed time since the preceding input callback.
An open, removal, malformed trace event or backward timestamp starts a
new interval. The first input in each interval has no gap. The summary
includes `longest_input_gap_ms` when a pair exists. Whole-file gaps can
include idle time outside a scan. The trace has no per-device identifier,
so gaps describe the input stream in the file. The reader applies no
timeout threshold.

A fully parsed trace exits 0 even when it records USB errors. A partial
parse retains the usable events, adds line-numbered warnings and exits 1.
Unrecognized input exits 1 without a report. Incorrect usage exits 2.
The existing 16 MiB input limit and no-overwrite export rules apply.

## Inspect a classic measuring-block map

```bash
axlescribe inspect-block-map tests/fixtures/sim-classic-block-map.csv
axlescribe inspect-block-map --json --output map.json tests/fixtures/sim-classic-block-map.csv
```

This command reads the English classic measuring-block CSV layout shown
in the [Ross-Tech channel-map example](https://www.ross-tech.com/vcds/tour/controller-channels-map.php).
It accepts UTF-8 or Windows-1252 input up to 16 MiB. The controller line
and five printed date/time cells precede the group header. A group can
contain one to four value/type pairs. A short group is valid. Quoted cells
can contain commas, doubled quotes and line breaks.

JSON v1 identifies the `source` as `vcds_classic_measuring_block_csv`.
`controller` holds the printed controller text, `date` holds the five
source cells, and `groups` retains row order. Each group has a `group`
string and ordered `fields` with `value` and `data_type` strings. Empty
cells, significant spaces, units, and repeated group numbers are preserved.

Exit 0 means the file parsed completely. It makes no claim about how
many groups the vehicle originally answered. With a recognized header,
a malformed group produces a warning with its line number. Recoverable
groups are returned with `complete: false` and exit 1. An unreadable or
unrecognized file exits 1 with an error on stderr. An unclosed quoted
cell can span the rest of the file. The warning identifies its opening
row, and earlier valid groups remain available. Incorrect usage exits 2.
The usual `--output` behavior saves complete or partial results to a new
file and refuses an occupied destination.

## Compare classic measuring-block maps

```bash
axlescribe compare-block-maps before.csv after.csv
axlescribe compare-block-maps --json --output map-changes.json before.csv after.csv
```

Both inputs use the [classic CSV layout](#inspect-a-classic-measuring-block-map).
Supply the earlier capture first. The comparison matches printed group
identifiers exactly, including leading zeros. Groups follow their first
appearance in the earlier capture, followed by new identifiers in the
later capture's order. A group with one row in each capture is compared
by field position using the printed value and data type. Differences in
controller labels produce a warning so you can verify the source.

JSON v1 uses source `vcds_classic_measuring_block_csv_comparison`.
The top-level `before` and `after` retain controller text, date,
completeness and parser warnings. Each group reports its `state` and
the ordered occurrences on both sides. A group can be `unchanged`,
`changed`, `observed_before_only`, `observed_after_only`, or
`ambiguous` when either file repeats its identifier. One-sided groups
describe the saved observations. For changed fields, `field_changes`
uses a one-based `position` and a JSON null for an absent field.

Exit 0 means both files parsed completely. A recoverable partial file
still produces a comparison with `complete: false` and exit 1. An
unreadable or unrecognized file or a failed output write also exits 1
with an error on stderr. Incorrect usage exits 2. `--output` writes
complete and partial results to a new file and refuses occupied paths.

## Inspect saved controllers

Run `axlescribe inspect [--json] <FILE> [<ADDRESS>]`. The command uses the
same offline input format and size limit as [import](#saved-auto-scan-import).
Use `--` before a filename beginning with a dash. An address consists of
exactly two or four ASCII hexadecimal digits. Matching ignores letter case,
preserves leading zeros, and treats `01` and `0001` as different addresses.

```bash
axlescribe inspect tests/fixtures/sim-autoscan.txt
axlescribe inspect --json tests/fixtures/sim-autoscan.txt 01
```

With no address, text output gives one row per observed controller with its
address, name, read state, available gateway status and fault count or
unread state. Partial counts are labelled. List JSON includes the full
controller objects from the import schema. With an address, both formats
show the available controller identity and fault records, including
saved identification, reported status and freeze frames. The detailed
text uses the same controller rendering as import.

An observed controller (a detail section or gateway status entry) takes
precedence over the `Scan:` line. A gateway-only controller is an
observation with unread faults. An address found solely on the `Scan:`
line is planned only. An address found in neither place is absent.

Inspection JSON version 1 includes `schema_version`, `source`, `complete`,
`warnings`, `vin`, `license_plate` and `chassis`. The `outcome` field is
`list` (with `controllers`), `observed` (with `address` and `controller`),
`planned_only` or `absent` (both with `address`). The `complete` field
describes the source report.

Exit 0 means the source report is complete and the command listed
controllers or found the requested observation. Exit 1 returns a result
for an incomplete report, a planned-only address or an absent
address. Incomplete results retain the available observations and source
warnings. Unreadable files or invalid reports exit 1 with an error on
stderr and no result. Invalid arguments exit 2 before the command opens
the file.

## Compare saved scans

Run `axlescribe compare [--json] <BEFORE> <AFTER>`. Supply the earlier
file first. Both inputs use the import format and size limit above.
The command reads both files locally and renders the comparison.

Different known VINs reject the comparison. A missing VIN produces a
warning and permits comparison by logical controller address. If both
reports give a part number (software or hardware) or serial and the values
conflict, the output shows each controller's identifiers and fault records
separately. A conflict alone cannot establish that someone replaced a module.
Controller identity matching uses the primary part numbers and serial.
Subsystem fields are used only for matching subsystem coding observations.
When both reports include different primary controller coding values for
the same address and the known identity fields have no conflict, the comparison
shows both printed strings in caller-supplied order. JSON v1 includes
`coding_change` with `before` and `after`.

Subsystem coding comparison requires a compatible parent controller and
the same literal printed subsystem number occurring exactly once under that
controller in each report. At least one known software part number, hardware
part number or serial number must match, and all shared known identifiers
must agree, ignoring case. When both observations have different printed
coding strings and both strings are usable, the comparison shows them
in the order of the subsystems in the before report. JSON v1 includes the
optional controller field `subsystem_coding_changes`, an array of objects
with string fields `number`, `before` and `after`.

Both coding comparisons preserve case, leading zeros and all-zero values
and skip absent values and placeholders such as `N/A` or `---`. A reported
change describes the two saved observations. Physical part continuity
remains unverified. An omitted change leaves open whether the coding stayed
the same, since it can also reflect missing or ambiguous evidence. Coding
differences leave identity and fault comparisons unchanged.

For matching addresses, the comparison groups observations by the printed
fault code, preserving leading zeros. Each address shows both controller read
states and gateway statuses. A missing address means the file contains no
observation for it. A scan plan alone supplies no controller or fault evidence.

| Outcome | Evidence |
| --- | --- |
| `new` | Seen after and absent from a fully read earlier fault list |
| `still_reported` | Seen on both sides, including in a partial list |
| `no_longer_reported` | Seen before and absent from a fully read later fault list |
| `unknown_before` or `unknown_after` | Seen on one side and the other side has insufficient evidence |

Comparison JSON version 1 contains `schema_version`, `complete`,
`before_vin`, `after_vin`, `warnings` and `controllers`. Each controller
has nullable before/after observations and read-state and gateway-status
change flags. An unavailable comparison yields a null flag. The `faults.kind`
field is `compared` with a list of codes, or `identity_changed` with separate
before/after records. Repeated codes retain every observation. A code's
`status_changed` is available only for one reported status on each side.

Exit 0 means both files imported completely, including when faults differ,
identity changes, or a gateway entry has no detailed read. Exit 1 produces a
partial comparison if either recognized file was incomplete.
Unreadable files, invalid reports and VIN mismatches produce an error on
stderr and no comparison. Exit 2 indicates incorrect usage.

## Save and copy local reports

`import`, `inspect` and `compare` accept `--output <PATH>`. The new file
contains exactly the text or version 1 JSON that the command would print.
The destination's parent directory must exist and its filesystem must
support hard links. AxleScribe finishes writing before it makes the new
file visible. On Unix the new report is readable only by its owner by
default. An existing file, including
an input scan, is refused. A partial result, a planned-only inspection and
an absent-address inspection can all be saved even though the command exits 1.
Input, usage and destination errors yield no new report.
Exports include the identifiers shown by the command. Keep real reports
under `captures/`.

Run these examples from the checkout root. The temporary directory keeps
each run separate. On macOS, the final command copies the saved text to the
clipboard.

```bash
report_dir=$(mktemp -d)
cargo run --locked -- import --output "$report_dir/scan.txt" tests/fixtures/sim-autoscan.txt
cargo run --locked -- inspect --json --output "$report_dir/engine.json" tests/fixtures/sim-autoscan.txt 01
cargo run --locked -- compare --json --output "$report_dir/changes.json" tests/fixtures/sim-autoscan.txt tests/fixtures/sim-followup.txt
pbcopy < "$report_dir/scan.txt"
```

## Print a workshop report

`axlescribe preview <SCAN> --output <NEW.html>` writes a self-contained
HTML file. Open it in your browser and choose Print or Save as PDF. The
file includes source warnings, identifiers and controller details. Unread
fault memory, a partial list and a controller that explicitly reports zero
faults are labelled separately. The same destination and exit rules apply
as for a text export, including exit 1 for a usable, incomplete scan.

```bash
report_dir=$(mktemp -d)
cargo run --locked -- preview tests/fixtures/sim-autoscan.txt --output "$report_dir/scan.html"
# On macOS, open the report in the default browser.
open "$report_dir/scan.html"
```

To print a workshop name, create `axlescribe/workshop.json` under
`$XDG_CONFIG_HOME`, or under `$HOME/.config` when the XDG setting is
unset. Use a JSON object with a text name, for example
`{"name":"Example Workshop"}`. A missing preference produces an unbranded
report. An unreadable or invalid preference produces an error before
export. Pass `--no-branding` to skip the preference and print without a name.

## Select a simulated module

`axlescribe --sim --list-modules` reads the built-in MQB gateway's
installation list. Each row represents a node reported by the gateway.
A listed node can have a known controller label, a CAN mapping without a
known label, or no supported mapping. The list preserves all three and
skips the reserved broadcast bit at node zero. If
the gateway list cannot be read, the command reports why and exits 1.
It does not substitute a sweep or contact the listed modules.

`axlescribe --sim --module 01` reads the engine directly. Supply a
logical address from the simulator's mapping. The command contacts only
that controller and can read it even when the gateway list is unavailable.
For example, `--module 08` selects the simulated climate controller,
which gives no answer. Its fault list remains unknown.

For a complete or partial direct read, the text report lists the part
number, software version, hardware number and version, component name and
dataset name. Versions retain leading zeros. A field without a value reads
`unknown` in text and `null` in the JSON `controller.identification`
object. For example, module `15` returns its part number but supplies no
component name.

Logical addresses use two or four hexadecimal digits, case-insensitively.
Leading zeros matter: `01` selects the engine, while `0001` has no mapping
in the simulator. The gateway itself can be selected as `19` even though
the demo gateway omits itself from its installation list.

Both operations support `--json`. A successful inventory or complete direct
read exits 0. An unavailable inventory, unmapped address, missing response,
failed read or partial result exits 1 with the available evidence. Invalid
arguments exit 2. Add `--extended-session` to a direct read to allow the
existing session fallback on that controller. For saved Auto-Scans, use
[`inspect`](#inspect-saved-controllers).

Both JSON results have `schema_version: 1` and `source: "simulation"`.
The inventory returns `outcome: "available"` and an array of `nodes`, or
`"unavailable"` with a `reason`. Direct reads report `complete`, `partial`,
`failed`, `no_response` or `unknown_address`. Inspect the `controller` for
available identification and faults, and `reasons` for read diagnostics.
For the initial probe, `no_response` means the transport confirmed the
send and the response deadline passed. An unconfirmed probe send is
`failed`. Both outcomes exit 1.

### Look up supported codes in the simulator

```bash
axlescribe --sim --module 01 --supported-codes
axlescribe --sim --module 01 --supported-codes --json
```

The built-in engine has a synthetic inventory of four supported codes.
Its ordinary, status-filtered fault read reports two of them, P0301 and
P0171. P0420 and P0300 are in the inventory but do not appear in that
read. The inventory is defined independently of the read result. It
applies only to this simulator fixture.

In JSON v1, `supported_codes` holds the inventory. Each entry has a
six-digit hexadecimal `code` and an `sae_code`. Other simulated modules
have `supported_codes: null` because their inventories are unknown. The
usual `outcome` describes the controller read, and `controller.faults`
holds the observed fault state and any records. For example, module `17`
responds with zero faults and has unknown inventory. The lookup exits 0
when both the inventory and a complete read are available, 1 when either
is unavailable or the read is partial, and 2 for invalid usage.

### Benchmark the simulated engine

```bash
axlescribe --sim --benchmark
axlescribe --sim --benchmark --json
```

The benchmark runs ten sequential direct reads of engine address `01`
on the in-process simulator. Each read uses the normal frame guard and
default scan timings. The result measures this synthetic workload on
the current host. Live benchmarking and expert timing overrides remain
deferred.

Text and JSON report attempts, successes, failures and elapsed
milliseconds. A success is a complete direct read. Failures are attempts
minus successes. Elapsed time is the monotonic duration of the entire
sequence of ten reads, reported in whole milliseconds. Simulator setup
and output formatting are outside the measured interval.

JSON v1 uses source `simulation` and address `01`. The timing appears
in `elapsed_ms`, and `complete` is true when all ten attempts succeeded.
The benchmark exits 0 when all reads succeed and 1 if any read fails.
Incorrect usage exits 2.

The benchmark requires `--sim` and accepts `--json`. Combining it with
`--module`, `--list-modules`, `--record-log`, `--supported-codes`, or
`--extended-session` is invalid usage.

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

## Protected functions

Use an authorized diagnostic tool for Login/Coding II, Security Access,
legacy PIN/SKC and SFD procedures. AxleScribe's CLI help lists these
handoffs. A gateway-list or fault read that receives the explicit UDS
security access denial (`0x33`) retains the refusal code and directs the
operator to an authorized tool. A fault list that could not be read
remains unknown. The denial alone does not identify which protection
mechanism the controller uses.

## Reading the report

| Section | Meaning |
|---|---|
| A module with its fields | It answered. A missing field was refused or is empty |
| `incomplete` | Reading stopped at that identifier. Later ones were not asked |
| `faults not read (...)` | The fault list is unknown |
| `No answer from` | The transport confirmed the probe send and the response deadline passed. The module may be absent or unreachable |
| `Scan failures` | Check the reported error. `transmit confirmation timed out` means the transport could not confirm the send |

The word in brackets after a fault (`active`, `stored`, `pending`, `info`)
comes from a simple provisional rule in [the DTC parser](../src/dtc.rs).
The status byte beside it is what the module said.

A whole-car scan exits 1 if no module yielded data or any module read
failed outright. An unconfirmed probe send counts as an outright failure
even if another module yielded data. The scan retains available
observations. Invalid usage exits 2. Otherwise the scan exits 0.

The JSON `complete` field tracks report completeness separately from
the process exit status. Missing responses, outright failures and
warnings set `complete: false`. A confirmed probe send followed by
silence can therefore produce `complete: false` and exit 0 when
another module yielded data and no read failed outright. Check the
report for incomplete fields and unread fault lists even after exit 0.

Send confirmation describes the evidence available to the application.
The simulator provides that evidence by echoing sent frames. Actual CAN
transmission and adapter confirmation behavior require bench verification.

## Source layout

| File | What it holds |
|---|---|
| [src/autoscan.rs](../src/autoscan.rs) | English text decoding and offline report parsing |
| [src/report.rs](../src/report.rs) | Shared report, simulation projection and schema version |
| [src/file_cli.rs](../src/file_cli.rs) | File commands, bounded input, output formats and exit status |
| [src/block_map.rs](../src/block_map.rs) | Saved classic measuring-block CSV parsing and output |
| [src/measurement_log.rs](../src/measurement_log.rs) | Saved measurement-log parsing and replay ordering |
| [src/optical_report.rs](../src/optical_report.rs) | Saved Standard optical bus report parsing and output |
| [src/hex_usb.rs](../src/hex_usb.rs) and [native/hex_usb.c](../native/hex_usb.c) | Standard HEX-V2 USB device descriptor probe on macOS |
| [src/hex_trace.rs](../src/hex_trace.rs) | Saved HEX-V2 USB event timeline, summary and input gaps |
| [src/profile.rs](../src/profile.rs) | Local scan-profile lookup by chassis selector |
| [src/inspect.rs](../src/inspect.rs) | Saved controller lookup and inspection output |
| [src/compare.rs](../src/compare.rs) | Vehicle and controller identity, fault matching and comparison output |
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
