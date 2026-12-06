# 0004 Model saved measuring-block maps directly

## Status

Accepted on 6 December 2026.

## Context

A classic VCDS measuring-block CSV contains controller and date metadata
and an ordered series of group rows with recorded values and data types.
The Auto-Scan diagnostic report describes controller identity and fault
reads. Its completion flag refers to the scan's diagnostic evidence.

## Decision

Parse saved map bytes into a dedicated model that keeps the source
metadata, group rows and field/type cells in source order. The map
reports parsing completeness. Reuse the local file-command output path to
render text or versioned JSON on stdout or to a new export file.

## Consequences

Callers can inspect saved values and recognize a partial parse. The
offline command requires only the saved CSV. Comparison and any later
vehicle reads have separate contracts.
