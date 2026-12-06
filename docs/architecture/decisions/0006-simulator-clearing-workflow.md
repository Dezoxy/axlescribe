# 0006 Design selected-module clearing in the simulator

## Status

Accepted for the simulator design on 6 December 2026 (roadmap step 37).
Step 38 implements [the simulator workflow](../../diagnostics.md#clear-selected-simulated-faults).
The scan transport remains read-only.

## Context

The demo engine and central electrics each have reported faults.
Starting a new CLI process creates a new simulated car. A saved
Auto-Scan provides historical evidence and cannot authorize a change to
that new instance. The existing direct read path can identify a selected
controller and read its faults through the frame guard.

## Evidence and scope

Allow an explicit selection of `01` (Engine), `09` (Central Electrics),
or both. Preserve the selected order. Reject empty, duplicate or
ineligible selections in full. Keep the same virtual car alive from
preflight through verification. Read the complete selection before any
change. Review each logical
address, the expected synthetic controller's software and hardware part
numbers, its fault inventory and the status mask used for the read.
Reject missing identities, incomplete fault reads and invalid selections
as a unit. Unselected modules do not determine eligibility.

Use an in-memory operation on the selected fixture state for a future
simulation. Change only the records shown in the confirmed fault list.
Keep unselected modules and records outside the mask intact, including
the demo engine's status-only record. A new matching fault is new
evidence and invalidates the plan. Preflight, recheck and readback use
the same mask. Ordinary scans retain their read-only frame guard.

## Confirmation and run files

1. Create a new, owner-local run directory exclusively. An existing path
   ends the run without replacing any content.
2. Save and synchronize the pre-clear report and initialize the journal.
   Record the simulator source, selected order, identities, fault codes
   and statuses, and the mask. Verify that the files were saved before
   offering confirmation.
3. Display the report path and selected evidence. Require the operator
   to type the exact ordered SIM addresses once, for example `SIM 01 09`.
   Cancellation, EOF or a mismatch ends this run with zero actions.
4. Re-read all selected modules and compare their identities and fault
   evidence with the saved snapshot. If anything differs or a read is
   incomplete, invalidate confirmation before the first action. Keep the
   confirmed evidence bound to each selected module when applying it.
5. Process each module serially. Append and synchronize an intent entry
   before touching that fixture. Record and synchronize the action
   outcome and the guarded readback. Advance only after both are
   verified. On the first refusal, uncertain action, persistence failure,
   unread verification or remaining reported faults, stop. Display each
   later module as unattempted. A choice applies to exactly one run.

## Verification and interruption

Keep action evidence and readback evidence separate. A confirmed action
followed by a complete read with zero reported faults verifies an empty
list for that module and mask at that instant. A different mask or
controller identity makes the result unverifiable. An empty list following
an uncertain action cannot establish that the action succeeded. If
faults remain, retain them. If readback fails, its result is unknown.

For a cooperative stop, report the completed operations and any
in-flight uncertainty. After process death, trust only complete,
synchronized journal records. An intent without a conclusive outcome is
uncertain, including a crash between recording intent and acting.
An outcome without verified readback retains that outcome with unknown
verification. A torn final journal record is incomplete evidence.
If the journal is damaged, report uncertainty wherever the retained
evidence cannot establish progress. Loss of a final summary does not
invalidate earlier journal evidence. A failed journal write stops further
actions.

Before any retry, require a new in-session preflight and operator
confirmation. A later CLI process starts a fresh fixture. It can read a
prior run's evidence but cannot reconcile that previous instance by
scanning the new one. Restarting or regenerating output must never
replay an action.

## Acceptance for a future implementation

- Exercise selection of the two eligible fixtures. Observe every action
  once, in displayed order, and preserve an unselected fixture's fault.
- Reject a mixed selection, unknown address, duplicate address, missing
  identity or unread selected fault list before the first action.
- Cancel at confirmation and inject a changed identity or fault list.
  Verify zero actions in every case.
- Verify the selected faults were cleared while the demo engine's
  unreported status-only record remains present in fixture state.
- Inject a pre-clear storage failure and an occupied destination.
  Preserve existing files and observe zero actions.
- Exercise definite refusal, missing acknowledgement, persistent faults
  and failed readback. Keep the outcome for each module that was
  attempted and identify each later module that was skipped.
- Compare confirmed action plus unknown readback with uncertain action
  plus empty readback. Verify neither is reported as a verified clear.
  Repeat with a mismatched readback mask.
- Interrupt before the first action, during an action and between
  modules. Kill and reopen after a synchronized intent, a recorded action
  and a verified readback. Exercise a torn journal entry and a final
  output failure. Verify that no action is
  repeated to produce a report. Check the original read-only frame tests.
