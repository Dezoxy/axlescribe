# Roadmap

The first real-car target is a **2013 Audi Q3 (8U)** connected to the owner's
**Mac** through their existing **HEX-V2 USB cable**.
The goal is to read diagnostic trouble codes (DTCs) and eventually clear
faults on multiple selected modules in one action. The roadmap includes a
desktop app, a terminal UI and a local web app.

Today the scanner runs against a simulated MQB car. The first-generation
Q3 is a PQ35 vehicle. Ross-Tech documents direct CAN diagnostics and lists
Q3 8U modules including a UDS instrument cluster. The gateway discovery
method, CAN addresses and diagnostic services supported by the target car
still need verification. [Platform background][q3-platform] ·
[Ross-Tech CAN coverage][can-coverage] · [Q3 module reference][q3-modules]

| Milestone | Done when |
| --- | --- |
| **1. Establish Q3 diagnostic coverage** | Review the sibling project evidence below. Record the source for each controller identity, address and protocol, and mark unknowns. Exercise successful and interrupted gateway discovery with synthetic fixtures. Report unsupported and unread modules explicitly. |
| **2. Prove the owner's HEX-V2 on macOS** | Identify the cable over USB on the Mac. On an approved bench, demonstrate that car-scan can enforce its frame guard, exchange a read request and response, and report a disconnect. Distinguish an unconfirmed send from a confirmed send with no reply. |
| **3. Read faults on the parked Q3** | Run a separately approved, narrowly scoped read-only scan. Compare module identification and DTCs with a reference tool. The scan reports refused, unread and unsupported results explicitly. |
| **4. Deliver the interfaces** | The desktop app, terminal UI and local web app each use the same Rust scan engine and report. Start in simulation, then validate each interface against the supported read-only workflow. |
| **5. Validate and release bulk clearing** | After the owner approves a separate clearing design, test the operation against simulation and a bench before any approved trial on the parked Q3. The operator can select multiple eligible modules and see the outcome for each one. |

## Evidence from the sibling VCDS project

Start with the vehicle-test and fresh-profile sections of `INVESTIGATION.md`
in the sibling `vcds-parallels-solution` repository. Its VCDS-on-Wine setup
recorded 22 gateway status entries and identified all 20 controllers it
queried in a successful Q3 scan. Other runs stopped during gateway discovery
before producing any controller sections. Use those cases to specify how
car-scan reports gateway status, controller identification and an incomplete
scan. An interrupted scan leaves fault status unknown.

Inventory relevant vehicle profiles, controller definitions and protocol
notes in the sibling project. For each candidate, record its origin,
permitted use and the controller variant it covers before importing it.
Keep real reports and traces private and build synthetic fixtures for the
shared test suite. A report can establish which controllers answered.
Wire addresses and protocol details need their own evidence.

## HEX-V2 on the Mac

The sibling project demonstrates the cable working with VCDS through Wine.
Native access from car-scan is still unverified. Ross-Tech documents USB HID
enumeration for the HEX-V2 and says it lacks generic serial pass-through.
USB detection is therefore the first check. The bench milestone also needs
to establish which outgoing diagnostic frames car-scan can control and
which transmission outcomes the cable can confirm. Record any limitation
before deciding whether the adapter design needs to change.
[Ross-Tech HEX-V2 specifications][hex-v2]

## Proposed implementation order

Use the existing CLI for the first hardware milestone. The proposed UI
order is **desktop app → terminal UI → local web app**. Desktop comes
first for the Mac workflow. The terminal UI gives the same workflow a
keyboard-driven interface. The local web app adds browser access. Start
with access on the Mac and decide the authentication and network boundary
before enabling phone access. Each interface displays the same structured
results and calls the same diagnostic operations. Select frameworks when
the corresponding milestone begins.

## Bulk clearing design to approve

- Proposed meaning of one action. The operator selects eligible modules
  from a fresh scan and confirms the list once. The engine executes a
  separately validated operation per selected module.
- Preserve a local pre-clear report. Show each module's outcome and read
  back faults to verify what remains. Surface timeouts and partial success
  explicitly, and require a new confirmation before retrying an uncertain
  or interrupted operation.
- Proposed initial eligibility. Keep brakes, steering and airbags read-only
  until the owner explicitly approves a supported policy for them. The
  final eligibility rules and confirmation flow are open decisions.
- [The current scan guard](../src/guard.rs) remains the contract for ordinary
  scans. A clearing implementation requires a separately approved change
  to the transmit policy, with its own tests and authorization for any
  real-car trial.

Keep real VINs, fault reports and traces in the gitignored `captures/`
directory. Use synthetic data in fixtures and public examples.

[q3-platform]: https://en.wikipedia.org/wiki/Audi_Q3#First_generation_(Typ_8U;_2011)
[can-coverage]: https://www.ross-tech.com/vcds/canbus.html
[q3-modules]: https://wiki.ross-tech.com/wiki/index.php/Audi_Q3_%288U/FS%29
[hex-v2]: https://www.ross-tech.com/vcds/hex-v2.php
