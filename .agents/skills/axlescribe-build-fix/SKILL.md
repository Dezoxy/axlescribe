---
name: axlescribe-build-fix
description: Diagnose and fix Rust compilation or Clippy failures in AxleScribe when asked to repair a local Cargo build or its Rust CI job.
---

# Fix an AxleScribe build

1. Reproduce the failing command using the Rust version pinned in
   `.github/workflows/ci.yml`. Use the recorded CI step for CI failures and
   `cargo build --locked` for local compile failures.
2. Read the primary diagnostic, the affected code and its callers. Fix
   the cause before addressing diagnostics that follow from it. Keep
   `Cargo.lock` and dependency versions intact unless the owner approves a
   dependency change.
3. Rerun the failing command after the smallest coherent fix. If a failure
   depends on tooling or the Rust version, identify the mismatch and
   separate it from code failures. Keep unrelated fixes outside the diff.
4. Run the verification commands in `AGENTS.md`. For a CLI behavior change,
   exercise the simulator. Report the original failure, what changed, and
   which checks passed or are still blocked.
