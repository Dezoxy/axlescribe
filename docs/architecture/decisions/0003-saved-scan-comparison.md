# 0003 Compare faults using reported controller evidence

## Status

Accepted on 6 December 2026.

## Context

Saved scans can contain a VIN, gateway entries, detailed controller reads
and interrupted fault lists. Two exports may have different coverage.
A logical address may also report different identifiers over time.

## Decision

Compare two imported reports in the Rust library. Reject conflicting VINs
and warn when a VIN is missing. Match logical addresses and keep observations
separate when known controller identifiers conflict. Classify faults by the
printed code and use a fully read fault list to establish absence. The CLI
renders the same result as text or versioned JSON.

## Consequences

A comparison can show that a code disappeared from a later successful read.
Whether the vehicle was repaired requires other evidence. Raw statuses and
duplicate code observations stay available. Scripts can use the import
completion signal even when the reports contain differences. The
[CLI contract](../../diagnostics.md#compare-saved-scans) defines the outcomes.
