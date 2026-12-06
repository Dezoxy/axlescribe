# 1. Start with simulation and guard outgoing frames

Date: 2026-12-06

## Status

Accepted

## Context

This record describes the implemented scanner baseline.

The initial scanner needed a repeatable way to exercise module discovery,
identification and fault reads before using vehicle hardware. The read-only
scope also needed enforcement at the actual transmit path. C-01 and C-03
describe those boundaries.

## Decision

Run the diagnostic stack against a simulated car connected by an in-process
CAN bus. Use `automotive` for UDS over ISO-TP with hardware adapter features
disabled. Keep the simulator and scanner in one CLI process.

At the scan entry point, wrap the tester adapter in a frame-level guard.
Only forward batches in which every outgoing frame satisfies the scan
allowlist. Assert the set of transmitted frames independently in tests.

## Consequences

- Repeatable tests can cover discovery, parsing, refusals and timeouts with
  synthetic data, with no external process or vehicle required.
- Guard enforcement sits below the request logic, so a change above it
  cannot broaden the allowed frames on the existing scan path by itself.
- The simulation cannot establish Q3 protocol coverage or adapter behavior.
  Hardware support requires separate evidence for RISK-001 and RISK-002.

## Related

- Workspace views `SystemContext` and `ScanComponents`.
- [Scanner entry point][scan] and [frame-spy tests][readonly].
- [Roadmap][roadmap] for the first Q3 and macOS hardware milestones.

[scan]: https://github.com/Dezoxy/axlescribe/blob/main/src/scan.rs
[readonly]: https://github.com/Dezoxy/axlescribe/blob/main/tests/readonly.rs
[roadmap]: https://github.com/Dezoxy/axlescribe/blob/main/docs/roadmap.md
