# AxleScribe architecture

AxleScribe is a local Rust diagnostic scanner. Today it discovers modules,
reads identification and reads diagnostic trouble codes (DTCs) from an
in-process MQB simulation. It imports English Auto-Scans into a report shared
with the JSON output for simulation, inspects saved controllers and compares
two saved scans. It also inspects saved Standard optical bus reports,
inspects and compares saved classic VCDS measuring-block maps, replays
saved named and legacy VCDS measurement logs and records a synthetic
measurement session. It can clear selected faults within one virtual car
session and inspect the saved evidence for that run. The macOS CLI can
also read a matching HEX-V2 USB device descriptor. The first real-car
target is the 2013 Audi Q3 8U on macOS. The [roadmap](../roadmap.md) tracks
target milestones and open design choices.

This documentation uses the `development-base` layout, including its
shared view styles, Structurizr workspace fragments and ADR format.

## Reading paths

- **Overview.** Start with [scope and current behavior](overview/01-axlescribe.md)
  and open `SystemContext` in the workspace.
- **Implementation.** Open `ScanComponents` and read [constraints](requirements/constraints.md)
  and [the simulator and frame guard decision](decisions/0001-simulator-and-frame-guard.md).
- **Hardware readiness.** Read [trust boundaries](security/trust-boundaries.md),
  [architecture risks](risks/architecture-risks.md) and the
  [roadmap](../roadmap.md).

## Proposed architecture plan

Keep the current C4 model tied to the executable. The CLI is one runtime
container. Its Rust library shares that process. The component views explain
offline file processing, guarded diagnostic requests, simulator clearing
and the native USB probe.
The [shared-report decision](decisions/0002-shared-diagnostic-report.md)
records how the paths expose their evidence to callers.

| Upcoming change | Design question to settle | Evidence of a working boundary |
| --- | --- | --- |
| Add the Mac desktop app | Which Rust operations and report types does the UI need? | A file chosen in the desktop app produces the same controller and fault results as the CLI. Add the desktop runtime to the container view when implemented. |
| Add the local web UI | Where does the server run, who may connect, and which report fields leave the process? | Record the access decision before exposing a listener. Show the browser, server and data crossing between them in the container view. |
| Connect the HEX-V2 | Where can we enforce the frame guard and observe transmit confirmation? | Use a dynamic diagram to review one proposed read, timeout and disconnect against bench evidence before a real-car trial. |

For each milestone, the roadmap owns scope and acceptance criteria. Record
a consequential choice and its trade-off in an ADR. Update a C4 view when
a runtime boundary, responsibility or data flow changes. Module-only edits
can be reviewed against the Rust code and its tests.

## Model and viewer

[workspace.dsl](workspace.dsl) is the entry point. Structurizr reads
fragments from [model/](model/), documentation sections from
[overview/](overview/), and decisions from [decisions/](decisions/).
The model covers the simulated scan and offline import, inspection,
comparison, replay, optical report inspection, chassis profile inspection,
simulated clearing with a local run journal and the native USB probe.

To validate from the repository root, use the same Structurizr image version
as `development-base`. The container reads the architecture directory and
has no network access during validation.

```bash
docker run --rm --network none -v "$PWD/docs/architecture:/w:ro" \
  structurizr/structurizr:2026.09.19 validate -workspace /w/workspace.dsl &&
docker run --rm --network none -v "$PWD/docs/architecture:/w:ro" \
  structurizr/structurizr:2026.09.19 inspect -workspace /w/workspace.dsl \
  --severity error,warning
```

Documentation and ADRs are attached to the workspace. Its two per-system
documentation checks are explicitly ignored in the model.

To browse the workspace locally, start the viewer with a temporary copy.
It can write layout state there. Open [localhost:8080](http://localhost:8080).

```bash
architecture_preview="$(mktemp -d)"
cp -R docs/architecture/. "$architecture_preview/"
docker run --rm -p 127.0.0.1:8080:8080 \
  -v "$architecture_preview:/usr/local/structurizr" \
  structurizr/structurizr:2026.09.19 local
```

## View register

| Key | Audience and question | Scope and omissions | Evidence and update trigger | Visual review |
| --- | --- | --- | --- | --- |
| SystemContext | Operator. What can I run today? | Operator, local scanner and HEX-V2 USB device. The simulated car is inside the scanner. | [CLI entry point](../../src/main.rs). Update when users, scope or external systems change. | Reviewed using the pinned renderer |
| Containers | Engineer. What application does the operator run? | One local CLI process and its external USB connection. | [CLI entry point](../../src/main.rs). Update when another process or store is added. | Reviewed using the pinned renderer |
| ScanComponents | Engineer. How does a diagnostic request reach a simulated module? | One process and its outbound request path. The overview explains responses and failure behavior. | [Scan entry](../../src/scan.rs), [guard](../../src/guard.rs), [virtual bus](../../src/vbus.rs) and [simulator](../../src/sim.rs). Update when responsibilities or paths change. | Reviewed using the pinned renderer |
| UsbProbeComponents | Engineer. What does native USB identification read? | The command, descriptor probe and external USB device. | [USB probe contract](../diagnostics.md#probe-the-hex-v2-usb-descriptor). Update if requests or data cross the USB boundary. | Included in workspace validation |
| ClearComponents | Engineer. How are simulated actions tied to confirmation and recovered evidence? | Guarded reads, simulator fixture state and the local snapshot and journal. | [Clearing CLI](../../src/clear_cli.rs), [session](../../src/sim_clear.rs) and [run journal](../../src/clear_run.rs). Update when confirmation, action or storage changes. | Included in workspace validation |

## Saved report import view

`ImportComponents` shows file parsing, controller inspection, comparison and
report formatting within the CLI. Measuring-block maps and measurement logs
share a CSV record reader, and each has a report that uses the local
command and export path.
The Standard optical bus report parser extracts the printed controller
and status rows for the same text, JSON and local export path.
Chassis profile inspection reads rows from a caller-selected local file
and uses the same output path.
The import path is documented in the [diagnostic reference](../diagnostics.md#saved-auto-scan-import).

## Decision records

- [0001 Start with simulation and guard outgoing frames](decisions/0001-simulator-and-frame-guard.md)
- [0002 Share diagnostic evidence across inputs](decisions/0002-shared-diagnostic-report.md)
- [0003 Compare faults using reported controller evidence](decisions/0003-saved-scan-comparison.md)
- [0004 Model saved measuring-block maps directly](decisions/0004-saved-measuring-block-maps.md)
- [0005 Replay saved measurement logs immediately](decisions/0005-saved-measurement-log-replay.md)
- [0006 Design selected-module clearing in the simulator](decisions/0006-simulator-clearing-workflow.md)
- [0007 Limit native HEX-V2 access to the USB device descriptor](decisions/0007-native-hex-v2-usb-probe.md)
- [ADR template](templates/adr.md). Add numbered records under `decisions/`
  and link them here. Keep the directory limited to importable ADRs.
