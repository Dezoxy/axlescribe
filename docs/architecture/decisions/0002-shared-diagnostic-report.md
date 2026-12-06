# 0002 Share diagnostic evidence across inputs

## Status

Accepted on 6 December 2026.

## Context

A saved Q3 Auto-Scan can identify a controller by logical address without
recording its CAN identifiers. The simulated scan engine works with concrete
CAN targets. The CLI, future desktop app and local web app need to represent
both sources without inventing evidence.

## Decision

Keep one Rust package with a library and thin CLI. File parsing builds a
source-tagged diagnostic report. The simulation has an adapter from its
existing transport-specific scan result into this same report. Preserve the
established simulator text output. Use serde and serde_json to serialize a
versioned JSON contract for either source.

The CLI imports one English text file selected by path, in memory. Keep
listed, unreachable and unread controller results distinguishable. Carry
available identifiers, fault status and freeze frames to local output.

## Consequences

The file path requires no bus access or vendor catalog. Renderers can consume
structured evidence directly. Consumers should check the schema version and
retain unknown fault reads when comparing reports. A scan-history database,
cross-scan comparison and additional input languages are future decisions.
