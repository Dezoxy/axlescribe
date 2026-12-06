---
name: axlescribe-coverage-gaps
description: Locate meaningful AxleScribe test gaps from cargo-llvm-cov reports or a coverage check failure, then verify targeted Rust regressions against the existing CI line floor.
---

# Investigate AxleScribe coverage gaps

Adapted from the development base's `test-coverage` command.

1. Record the revision and check `.github/workflows/ci.yml` for the pinned
   Rust and `cargo-llvm-cov` versions and current coverage commands. Use the
   matching `llvm-tools-preview` component. Prefer the `coverage` job summary
   and `rust-coverage` artifact for that revision when available. Run locally
   with the pinned tools when CI has no usable report. Record an unavailable
   tool, missing artifact or failed instrumented run as missing coverage
   evidence. A failed test needs diagnosis before its run can serve as a
   baseline. Record the platform too, since local macOS coverage and the
   Linux CI result can exercise different code.
2. Use the summary to find affected files and LCOV `SF` and `DA` entries to
   locate source lines with zero hits. The 90% floor applies to total source
   line coverage. Inspect the source and existing assertions before labeling a
   behavioral gap. A zero-hit line only describes that run, and a hit does not
   prove the intended outcome was asserted.
3. Prioritize a specific user-visible failure or safety invariant over easy
   lines. Use the nearest existing harness and add an assertion that would
   fail if the behavior regressed. For instance, for a timeout or refusal in
   scanning, check `tests/misbehaving.rs` and `tests/sim_scan.rs` for the
   relevant report state. For transmitted frames, consult `tests/readonly.rs`
   and the documented allowlist. For a file command that exits 1, check
   whether the existing CLI tests already assert a usable partial result or
   an error with no result. Use synthetic fixtures, the simulator and the
   existing frame spy. Real hardware and captures are outside these checks.
4. Run the focused test and the repository's verification checks. Regenerate
   coverage with the same tool versions and invocation. Report the scenario
   and assertion verified, source coverage before and after if measured, the
   total floor outcome and any evidence still missing.

## Reproduce the coverage job locally

From the checkout root, select the versions from the workflow and confirm
the tools are available. The fresh directory keeps the LCOV file separate
from other runs.

```bash
coverage_dir=$(mktemp -d) &&
  cargo llvm-cov --locked --lcov --output-path "$coverage_dir/lcov.info" &&
  printf 'LCOV: %s\n' "$coverage_dir/lcov.info" &&
  cargo llvm-cov report --summary-only --fail-under-lines 90
```
