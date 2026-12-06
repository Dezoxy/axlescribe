# 7. Limit native HEX-V2 access to the USB device descriptor

Date: 2026-12-06

## Status

Accepted

## Context

The saved USB event reader explains the host-side timeline from past
Badrax sessions. The project needs an independent way to check whether
macOS can read USB identity from a connected cable. Live CAN transport
still requires evidence about frame control and transmit confirmation.

## Decision drivers

- Keep vehicle communication in simulation for this increment.
- Verify access to the standard descriptor with a bounded request and
  avoid collecting unique device identifiers.
- Preserve the existing CAN guard and live transport approval boundary.

## Considered options

- Keep using saved traces. This adds no host dependencies and provides no
  direct check of current descriptor access.
- Read the device descriptor through native macOS USB APIs. This exercises
  USB access and adds a platform-specific binding.

## Decision

Use IOKit on macOS to match exactly one device with VID/PID `0483:a0cb`
and issue the standard USB `GET_DESCRIPTOR(Device)` request. Print the
validated descriptor's VID, PID, device release number and configuration
count. Leave HID reports and live vehicle communication outside the probe.

## Consequences

The CLI gains a USB-only check for the matching cable. It requires
a single VID/PID match and OS permission for the operation.
C-03 still governs live vehicle communication. The roadmap tracks the
remaining transport evidence and approvals.

## Related

- [Constraints](../requirements/constraints.md)
- [Architecture model](../README.md#view-register)
- [USB probe contract](../../diagnostics.md#probe-the-hex-v2-usb-descriptor)
- [Live transport roadmap](../../roadmap.md#badrax-pack-and-hex-v2-on-the-mac)
