# 0005 Replay saved measurement logs immediately

## Status

Accepted on 6 December 2026.

## Context

A saved VCDS measurement log may contain multiple recording sections,
each with a timestamp column for every signal. Signals in the same CSV
row can have different timestamps, and a new recording can reset its
clock.

## Decision

Replay sections in file order and emit each section's readings in
timestamp order using each signal's own time. Render the ordered result
immediately, with parsing completeness and diagnostics exposed through
the existing offline CLI conventions. This makes the output deterministic
and lets callers consume it without waiting through the recorded intervals.

## Consequences

The parser buffers readings for ordering. A recoverable parse can emit a
partial report and return a failure status. The command operates on saved
files and needs no simulator, vehicle connection or playback clock.
