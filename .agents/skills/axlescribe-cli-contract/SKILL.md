---
name: axlescribe-cli-contract
description: Define and verify AxleScribe CLI compatibility when changing arguments, exit codes, stdout or stderr, versioned JSON, or saved report artifacts.
---

# Verify the AxleScribe CLI contract

Adapted from the development base's `contract-first` skill.

1. Before editing, identify what a user or script observes and write down the
   expected behavior for the affected command. Start with `docs/diagnostics.md`
   and the help in `src/main.rs`. Trace file command behavior to
   `src/file_cli.rs` and JSON fields and variants to `src/report.rs`,
   `src/inspect.rs` or `src/compare.rs`. Use existing integration assertions
   to resolve what callers can observe. Surface discrepancies before choosing
   which behavior to change.
2. Review compatibility before implementation. Check accepted flags and
   positional arguments, output placement, exit status, schema version, field
   names and types, nulls versus omitted fields, and outcome variants. Preserve
   existing consumers and fixtures for compatible changes. Take breaking
   changes to the owner with their impact and a versioning or migration
   proposal. For a change to diagnostic requests or read-only policy, follow
   the approval boundary in `AGENTS.md`.
3. Exercise the built binary through its normal CLI. Extend the relevant
   integration test for a regression existing tests would miss. Assert status,
   stdout and stderr independently. Parse JSON and assert its version and
   relevant evidence. For an export, check the artifact, its relation to
   stdout, and whether a failed command leaves an existing destination intact.
   Preview produces HTML and has its own assertions in `tests/preview.rs`.
4. Run the affected tests with the Rust toolchain pinned in
   `.github/workflows/ci.yml`. Sync affected help and diagnostics documentation.
   Report the observed behavior for each affected path and any behavior still
   unverified. Use tracked synthetic fixtures and the simulator. Keep real
   vehicle data under `captures/`.

## Example: import and export

Use `tests/import.rs` and `tests/export.rs` as the executable examples.
A JSON import of `tests/fixtures/sim-autoscan.txt` exits 0 and prints a
version 1 report with source `vcds_auto_scan` and `complete: true`.
An import of `tests/fixtures/sim-interrupted.txt` exits 1 with a usable
report on stdout. An unreadable input also exits 1, but reports an error on
stderr with no result. Omitting the input is a usage error (exit 2).
Across import and simulation, preserve the difference between an unread
fault list and a read list with zero faults.

For a usable import result, `--output` places the same bytes in a new file
and leaves stdout empty, including for a partial report. An occupied
destination is refused and its existing bytes are preserved.

Run from the checkout root with the CI-pinned toolchain selected:

```bash
cargo test --locked --test import --test export
```
