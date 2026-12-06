# 2013 Audi Q3 8U diagnostic coverage

The owner's HEX-V2 and VCDS on Wine reached 20 controllers on this Q3.
The gateway listed 22. These observations establish a baseline for module
discovery and identification. Native macOS communication, CAN addressing and
per-controller fault reads still need verification in AxleScribe.

## Evidence and scope

- **Vehicle results.** The sibling `vcds-parallels-solution` working copy
  records the 3 December 2026 trials in the “Vehicle test and Auto-Scan” and
  “Finder fresh-profile build” sections of `INVESTIGATION.md`. These sections
  include local edits beyond commit `62b6609`. The table below was checked
  against a successful saved report under `private/usb-trace.0I5QBf`.
  The reports remain private.
- **File source.** The inventory comes from the installed
  `Badrax VCDS v1.6.app/Contents/Resources/English`. Each selected file was
  compared byte for byte with the same relative path under the sibling's
  `private/EN`. Package 1.6 is the Mac wrapper version. The sibling records
  VCDS 24.7.1 and scan data version DS356.3.
- **Host and vehicle protocols.** USB HID is the Mac-to-cable connection.
  The sibling records controller identification over CAN at address 19.
  Eight controller sections name a ROD dataset, which VCDS uses for UDS.
  Neither the report nor the recorded HID timing establishes CAN request and
  response identifiers, gateway-list encoding or the diagnostic services used
  by the other controllers. [Auto-Scan documentation][autoscan] ·
  [HEX-V2 specifications][hex]

## Controllers and matching files

Addresses are the two-digit logical addresses in the successful scan. The
part number identifies the reported controller variant. Label and ROD entries
give **filenames** found in the installed payload. A ROD entry supports a UDS
classification at that address. A dash means the report supplied no such
filename. For address 17 the report appends the selector `-SRI1` to the label
basename.

Identification is observed when the successful report supplies a detailed
controller section. A gateway-only entry establishes the logical address and
display name. The controller variant, diagnostic protocol and supported reads
are unknown for those entries. For all controllers, the specific on-wire
identification requests and support for fault or other diagnostic reads are
unknown in AxleScribe. The evidence records the vendor tool's results.

| Address | Controller | Reported part number | Label file | ROD file | Diagnostic protocol | Identification read |
| --- | --- | --- | --- | --- | --- | --- |
| 01 | Engine | 03L 906 018 PH | 03L-906-018-CFF.clb | EV_ECM20TDI01103L906018PH.rod | UDS (reported ROD) | Observed in saved scan |
| 02 | Transmission | 0BH 300 012 A | 0BH-927-711.clb | EV_TCMDQ500021_001_VW36.rod | UDS (reported ROD) | Observed in saved scan |
| 03 | ABS | 5N0 614 109 AS | 5N0-614-109-C6.clb | — | Unknown | Observed in saved scan |
| 04 | Steering angle | Unknown (gateway entry only) | — | — | Unknown | Unknown |
| 08 | Climate control | 8U0 820 043 E | 8P0-820-043.lbl | — | Unknown | Observed in saved scan |
| 09 | Central electrics | 8X0 907 063 N | 8X0-907-063.clb | — | Unknown | Observed in saved scan |
| 10 | Parking assistance | 8X0 919 475 N | 8X0-919-475.clb | EV_EPHVA18AU21X0000_003.rod | UDS (reported ROD) | Observed in saved scan |
| 15 | Airbags | 8U0 959 655 B | 8X0-959-655.clb | EV_AirbaAU10SMEAU316_001.rod | UDS (reported ROD) | Observed in saved scan |
| 16 | Steering wheel | 8X0 953 501 D | 8X0-953-569.clb | EV_VW360SteerWheelUDS.rod | UDS (reported ROD) | Observed in saved scan |
| 17 | Instruments | 8U0 920 940 E | 8X0-920-KOM-V1.clb | EV_Kombi_UDS_VDD_AU10.rod | UDS (reported ROD) | Observed in saved scan |
| 19 | CAN gateway | 8U0 907 468 Q | 8X0-907-468.clb | — | Unknown (CAN transport observed) | Observed in saved scan |
| 22 | All-wheel drive | 0BS 907 554 D | 0AY-907-554-V1.clb | — | Unknown | Observed in saved scan |
| 25 | Immobilizer | 8U0 920 940 E | 5K0-920-xxx-25.clb | EV_Immo_UDS_VDD_AU10.rod | UDS (reported ROD) | Observed in saved scan |
| 42 | Driver door | 8X0 959 793 H | 8X0-959-793.clb | — | Unknown | Observed in saved scan |
| 44 | Steering assist | 5N1 909 144 R | 5N1-909-144.clb | — | Unknown | Observed in saved scan |
| 46 | Central convenience | Unknown (gateway entry only) | — | — | Unknown | Unknown |
| 52 | Passenger door | 8X0 959 792 H | 8X0-959-792.clb | — | Unknown | Observed in saved scan |
| 53 | Parking brake | 3AA 907 801 H | 3AA-907-801.clb | — | Unknown | Observed in saved scan |
| 55 | Headlight range | 8X0 907 357 C | 8X0-907-357.clb | EV_HeadlRegulBasic.rod | UDS (reported ROD) | Observed in saved scan |
| 5F | Infotainment | 8U0 035 193 R | — | — | Unknown | Observed in saved scan |
| 62 | Left rear door | 8X0 959 795 C | 8X0-959-795.clb | — | Unknown | Observed in saved scan |
| 72 | Right rear door | 8X0 959 795 C | 8X0-959-795.clb | — | Unknown | Observed in saved scan |

The rear doors share a part number and label. Instruments and immobilizer
share a part number but report different datasets. Preserve the logical
address when matching a controller. Infotainment returned identification
even though VCDS reported no label.

## Scan outcomes to exercise

| Sibling observation on this vehicle | Expected behavior for AxleScribe |
| --- | --- |
| Successful discovery returned 22 gateway entries and 20 detailed identifications. | Keep “listed”, “queried” and “identified” counts separate. A gateway status alone cannot establish the result of a fault read. |
| The 15:35 auto-detect run returned 21 sections, with 12 identified and nine unreachable. Engine and transmission reachability changed between runs. | Preserve partial results and record each unread controller in that scan. |
| A manual profile with 27 candidate addresses produced 13 detailed sections. | Identify the source of the target list. A candidate address alone does not establish that the vehicle has that controller. |
| Some auto-detect runs ended at gateway discovery with zero controller sections, even after a standalone gateway list succeeded. | Surface discovery failure and leave unread fault results unknown. A previous successful list cannot certify the current scan. |

Existing [simulator tests](../tests/sim_scan.rs) cover a gateway list, a silent
target, an unsupported node and a table sweep. [Failure tests](../tests/misbehaving.rs)
exercise refused and malformed gateway lists. The simulator uses an MQB
installation-list identifier and address mapping.

The Q3 report records decoded gateway statuses and logical addresses. The
existing evidence does not establish the request service and identifier, the
response record layout and status encoding, or the CAN request and response
IDs for the gateway and each controller. Step 14 needs an independently
usable source for those fields before a synthetic fixture can represent Q3
discovery. The current [identifier definitions](../src/ident.rs) and
[address table](../src/modules.rs) describe the MQB simulation. A later
read-only fixture also needs evidence for the service on an identified
controller variant.

## Installed file inventory and import status

The owner's main checkout contains a private copy of the installed English vehicle
catalog at `local-data/vcds/DS356.3-English/`. The import preserves the
original relative paths for the 18,373 files listed below. Each copied file's
size and SHA-256 digest matched its entry in
`captures/vcds-catalog-inventory.tsv`. Git ignores both the local catalog
and its inventory. A fresh clone requires its own local data.

The owner's saved `8UM` manual Q3 profile is in
`local-data/vcds/MyAutoScan.txt`. The catalog directory contains its own
bundled file with the same name. From a linked worktree, use
`git config --local --get axlescribe.vcdsData` to locate the shared data
directory on this Mac. The `8UM` profile lists 27 candidate controller
addresses for the owner's Q3.

The catalog files total **69,639,615 bytes (69.64 MB or 66.41 MiB)**.
Counting nonblank, noncomment rows in the bundled `AutoScan.txt` gives
**290 factory chassis profiles** with 259 distinct chassis codes. The
290 rows include 137 VW, 68 Audi, 28 Škoda, 26 SEAT, five SEAT/CUPRA
and 26 other entries. The custom `8UM` profile is counted separately.

A chassis profile describes a scan configuration and may span models,
years or a regional variant. For example, the 8U entry covers the Audi
Q3 and RS Q3 from 2012 to 2018, including the owner's 2013 Q3. The file
also has separate North American and later-generation Q3 entries.
The catalog alone cannot establish an exact number of distinct car models
or which operations AxleScribe supports on them. [Auto-Scan documentation][autoscan]

| Installed paths | Observed contents | Relevance to AxleScribe |
| --- | --- | --- |
| `AutoScan.txt`, `MyAutoScan.txt` | Bundled chassis catalog and custom-profile file | Candidate controller lists. A vehicle's observed installation list can differ. The sibling's manual Q3 profile is documented in its investigation. |
| `Labels/` | 2,885 files including 1,200 LBL and 1,631 CLB | Controller-specific metadata. The table above identifies the filenames selected on this Q3. |
| `UDS_EV/` | 15,467 files including 15,465 ROD | Variant-specific diagnostic descriptions. Eight filenames matched the Q3 report. |
| `Codes.dat`, `Scaling/` | One data file and 17 scaling-directory files | Candidates for fault descriptions and value conversion. Their decoding and applicability were not established in this audit. |
| `License.rtf` | Bundled VCDS terms | Reviewed alongside Ross-Tech's published terms to assess import scope. |

Use the vehicle observations and file inventory to record coverage gaps and
design synthetic cases. The installed license and Ross-Tech's published terms
call for prior written consent for use of VCDS as a reference tool to develop
a similar product and for redistribution. The reviewed material contains
no separate grant for those uses. The CLI reads saved Auto-Scan reports independently of this catalog.
Vendor catalog decoding remains outside the importer. [Ross-Tech terms][terms]

## Coverage beyond this Q3

The long-term goal is read-only scanning across the vehicles VCDS supports.
Track verified coverage by chassis, controller variant, transport, adapter
and operation. Reading identification and reading faults each need their
own evidence. Catalog size alone establishes neither. Older platforms can
require K-line, while Ross-Tech documents HEX-V2 coverage exceptions such
as Lamborghini models requiring HEX-NET. Start with this Q3 and record
adapter limitations as coverage expands. [HEX-V2 compatibility][hex]

## Specialist diagnostics and post-Q3 evidence

For roadmap step 48, MOST has the clearest public evidence for an offline
result fixture. Each live function requires a compatible controller and
a separately verified case.

- **MOST optical bus.** The Q3 report identifies gateway `19` and
  infotainment `5F`. The MOST ring and optical test remain unverified.
  Ross-Tech requires an actual MOST network and specifies HEX-V2 or
  HEX-NET for UDS gateways. It documents plain-text export. The linked
  A4 B8 report is pasted public output with electrical and optical
  columns. A raw export and Q3 case remain unavailable.
  [Optical bus manual][optical] · [Pasted A4 B8 report][optical-case]
- **Battery history.** A controller must store supported history data,
  usually at `19` or `61`. The Q3 inventory includes `19` and has no
  observed `61`. History capability at `19` is unverified. Ross-Tech
  documents raw export to Logs and shows the Toolbox UI. A usable raw
  sample remains unavailable. [History data manual][history-data]
- **EDC15/16 mileage.** Ross-Tech supports selected EDC15/16 engine ECUs.
  The Q3 report identifies a UDS 2.0 TDI engine ECU. A compatible controller
  variant and separate ECU mileage result remain unverified. The manual
  shows the UI without a saved-result format. [Mileage manual][mileage]
- **Legacy TDI timing graph.** The graph requires a supported VE
  rotary-pump TDI and matching timing curve. It uses Basic Settings,
  which is outside the approved frame policy. The Q3 evidence contains
  no matching case or saved graph result. [Timing checker][timing]

For roadmap step 49, all four post-Q3 candidates lack a target-specific
vehicle capture in the repository. The HEX-V2 is vendor-supported for
dual K-line. Legacy CSV replay supplies file-format evidence, and its
samples do not establish the vehicle transport. Ross-Tech documents
HEX-V2 support for Crafter 2E/2F, whose CAN/UDS diagnostics use different
logical addresses and lack the conventional VW gateway. Dual-ECU support
needs a target with both engine controllers observed. Ross-Tech shows
combined measurements at `31` on a dual-ECU vehicle. DoIP requires a
compatible interface, such as the HN2 HEX-NET for VCDS. The next vehicle
and adapter remain owner decisions. [HEX-V2 compatibility][hex] ·
[Crafter 2E/2F][crafter] · [Dual-ECU measuring blocks][dual-ecu] ·
[HEX-NET DoIP][hex-net]

[autoscan]: https://www.ross-tech.com/vcds/tour/autoscan.php
[hex]: https://www.ross-tech.com/vcds/hex-v2.php
[terms]: https://store.ross-tech.com/store-terms-and-conditions/
[optical]: https://www.ross-tech.com/vcds/tour/optical-bus.html
[optical-case]: https://forums.ross-tech.com/index.php?threads/37759/
[history-data]: https://www.ross-tech.com/vcds/tour/history-data.php
[mileage]: https://register.ross-tech.com/vcds/tour/EDC-15-Mileage.php
[timing]: https://www.register.ross-tech.com/vag-scope/TDIGraph.php
[crafter]: https://wiki.ross-tech.com/wiki/index.php/VW_Crafter_%282E%29
[dual-ecu]: https://www.register.ross-tech.com/vcds/tour/m-blocks.php
[hex-net]: https://www.register.ross-tech.com/vcds/hex-net.php
