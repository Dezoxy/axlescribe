---
name: axlescribe-docs-sync
description: Audit an AxleScribe diff for stale documentation after changing CLI behavior, tests, CI gates, diagnostic capabilities, or agent instructions.
---

# Sync AxleScribe documentation

Adapted from the development base's `docs-sync` skill.

1. Inspect the diff against the target base plus the working tree, including
   new files relevant to the task. Identify which public claims changed.
2. Check `README.md` for the quick start and capability status. Check
   `docs/diagnostics.md` for allowed requests, exit statuses and source
   layout, and `docs/roadmap.md` for planned versus verified milestones.
   For workflow changes, compare `AGENTS.md`, `CONTRIBUTING.md`,
   `.github/workflows/ci.yml` and the relevant project skills or agent
   roles. For an architecture change, check the relevant model views and
   decision records under `docs/architecture/`.
3. Trace each affected claim to its owning code, test, configuration or
   recorded verification. Check changed relative links. Review any change
   requiring owner approval with the parent chat before editing it. Fix the
   documentation the diff invalidates.
4. Report what you checked, which claims changed and any remaining gaps.
   Describe test results as simulated whenever they used the simulator.
