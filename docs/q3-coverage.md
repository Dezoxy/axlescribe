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
part number identifies the reported controller variant. The last two columns
give **filenames** found in the installed payload. A ROD entry is evidence
for UDS at that address. A dash means the report supplied no such filename.
For address 17 the report appends the selector `-SRI1` to the label basename.

| Address | Controller | Reported part number | Label file | ROD file |
| --- | --- | --- | --- | --- |
| 01 | Engine | 03L 906 018 PH | 03L-906-018-CFF.clb | EV_ECM20TDI01103L906018PH.rod |
| 02 | Transmission | 0BH 300 012 A | 0BH-927-711.clb | EV_TCMDQ500021_001_VW36.rod |
| 03 | ABS | 5N0 614 109 AS | 5N0-614-109-C6.clb | — |
| 04 | Steering angle | Gateway entry only | — | — |
| 08 | Climate control | 8U0 820 043 E | 8P0-820-043.lbl | — |
| 09 | Central electrics | 8X0 907 063 N | 8X0-907-063.clb | — |
| 10 | Parking assistance | 8X0 919 475 N | 8X0-919-475.clb | EV_EPHVA18AU21X0000_003.rod |
| 15 | Airbags | 8U0 959 655 B | 8X0-959-655.clb | EV_AirbaAU10SMEAU316_001.rod |
| 16 | Steering wheel | 8X0 953 501 D | 8X0-953-569.clb | EV_VW360SteerWheelUDS.rod |
| 17 | Instruments | 8U0 920 940 E | 8X0-920-KOM-V1.clb | EV_Kombi_UDS_VDD_AU10.rod |
| 19 | CAN gateway | 8U0 907 468 Q | 8X0-907-468.clb | — |
| 22 | All-wheel drive | 0BS 907 554 D | 0AY-907-554-V1.clb | — |
| 25 | Immobilizer | 8U0 920 940 E | 5K0-920-xxx-25.clb | EV_Immo_UDS_VDD_AU10.rod |
| 42 | Driver door | 8X0 959 793 H | 8X0-959-793.clb | — |
| 44 | Steering assist | 5N1 909 144 R | 5N1-909-144.clb | — |
| 46 | Central convenience | Gateway entry only | — | — |
| 52 | Passenger door | 8X0 959 792 H | 8X0-959-792.clb | — |
| 53 | Parking brake | 3AA 907 801 H | 3AA-907-801.clb | — |
| 55 | Headlight range | 8X0 907 357 C | 8X0-907-357.clb | EV_HeadlRegulBasic.rod |
| 5F | Infotainment | 8U0 035 193 R | — | — |
| 62 | Left rear door | 8X0 959 795 C | 8X0-959-795.clb | — |
| 72 | Right rear door | 8X0 959 795 C | 8X0-959-795.clb | — |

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
installation-list identifier and address mapping. Before introducing a Q3
wire fixture, obtain independently usable evidence for gateway discovery,
request and response addressing, and one read-only service on an identified
variant. The current [identifier definitions](../src/ident.rs) and
[address table](../src/modules.rs) remain simulation evidence.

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

[autoscan]: https://www.ross-tech.com/vcds/tour/autoscan.php
[hex]: https://www.ross-tech.com/vcds/hex-v2.php
[terms]: https://store.ross-tech.com/store-terms-and-conditions/
