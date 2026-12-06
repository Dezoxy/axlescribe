## Scope and current behavior

The operator runs a local command and receives a text report of discovered
modules, identification fields and diagnostic trouble codes (DTCs). The
CLI can import, inspect or compare saved reports, replay saved measurement
logs, record a synthetic measurement session and start an in-process
simulated car. A separate workflow clears confirmed fault records from
selected simulation fixtures and records action and readback locally.
On macOS, the CLI can also read a matching HEX-V2 USB device descriptor.
Real vehicle access, CAN adapters, desktop, terminal and web interfaces,
and live clearing are roadmap items.

![Operator and current scanner](embed:SystemContext)

### How a saved file becomes a report

The CLI reads a bounded file and passes its bytes to the importer.
The Rust library decodes the text and assembles a report with its source,
logical controller addresses and fault-read outcomes. The CLI writes text
or versioned JSON to stdout or to a new file selected by the operator.
This path requires no catalog, database or
vehicle connection. The simulated engine can project its results into the
same report for JSON consumers.

For inspection, the CLI passes one imported report to the Rust library.
The library lists its observed controllers or looks up one by logical
address, using the report's scan plan to distinguish a planned-only
address from an absent address.

For comparison, the CLI passes two imported reports to the Rust library.
The library matches controller addresses and classifies the fault evidence.
Future interfaces can consume the same result.

For measuring-block map inspection, the command passes classic VCDS CSV
bytes to the block-map parser. It preserves the file metadata, ordered
group rows, field values and parsing completeness in a map report. The CLI
uses the existing text, JSON and local export path for that report.
For map comparison, the same parser reads both inputs. The block-map
component matches printed group identifiers, compares fields by position
where each capture has one occurrence, and retains duplicates and
warnings for review.

For measurement replay, the parser processes sections in file order and
orders readings inside each section by timestamp. Named readings carry
a per-signal timestamp. Legacy fields share the timestamp of their
measuring-block group. The command emits the resulting report immediately. Classic map inspection and
measurement replay share CSV record decoding and quote checks.

For synthetic recording, the CLI passes a staging writer to the
measurement recorder. The recorder writes simulated observations and
virtual timestamps using the named replay CSV layout. The CLI then
publishes the CSV to a new local file. Replay reads this file through
the same parser as saved named VCDS logs. Recording uses no CAN transport.

For chassis profile inspection, the parser selects matching rows from a
local profile file and preserves their entry tokens. A profile describes
scan configuration. Observed controllers and read outcomes come from a
saved Auto-Scan or a simulated scan.

For Standard optical bus report inspection, the CLI passes saved report
bytes to the optical table parser. It retains controller labels,
electrical and optical results, and available preamble metadata. The
parser returns warnings for malformed rows independently of the printed
diagnostic outcomes. The CLI formats and writes the result through its
local output path.

![Saved diagnostic file paths](embed:ImportComponents)

### How a simulated scan runs

1. The CLI starts the simulated modules and gives the scan engine the
   tester end of the virtual Controller Area Network (CAN) bus.
2. The scanner tries the gateway installation list first. If it cannot use
   the list, it probes its table of known addresses. It reads supported
   fields and fault records from modules that answer.
3. The tester protocol stack uses Unified Diagnostic Services (UDS) over
   the ISO transport protocol (ISO-TP). Every outgoing tester frame passes
   the frame guard before it reaches the bus. The diagram shows that request
   direction. The virtual bus delivers replies back to the tester, and
   the scanner decodes them into a report.
4. The CLI prints the report and reports an outright scan failure through
   its exit status. Missing fields or unread faults can still appear in a
   report with a successful exit status. An unread fault list is unknown.

The CLI also exposes two narrower operations on the same virtual bus.
Listing modules reads the gateway installation list without a fallback
sweep. Direct selection resolves a logical address through the known
module table and sends the scan's guarded reads to that controller only.

![Diagnostic request path inside the CLI](embed:ScanComponents)

### How simulated clearing records evidence

The CLI starts one virtual car for preflight, confirmation and readback.
The clearing session uses the guarded direct read path throughout.
Before prompting, it stores the selected identities, mask and fault
records in a new local run directory. After ordered confirmation,
it rechecks the full selection. For each controller, a synchronized
intent precedes the in-memory action. The session matches the confirmed
identity and fault records under the fixture lock before removing visible
records. The action changes fixture state directly. It sends no clearing
frame.

The journal stores action and readback separately. Inspection reconstructs
observed progress from the saved evidence and exposes missing or uncertain
results. It performs no actions and starts no virtual car.

![Simulated clearing and local run evidence](embed:ClearComponents)

### Evidence and next milestone

Simulation tests exercise discovery, frame restrictions, response errors
and CLI behavior. Clearing tests exercise fixture state, guarded readback,
scripted stops and journal recovery. The simulated devices and scanner encode
shared protocol assumptions. Confirm the Q3's gateway and module behavior
against a reference scan or trace before treating the simulation as evidence
of car coverage.
See the [roadmap][roadmap].

[roadmap]: https://github.com/Dezoxy/axlescribe/blob/main/docs/roadmap.md
