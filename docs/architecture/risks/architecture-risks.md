## Architecture risks

The maintainer reviews these risks before hardware support advances.

| ID | Current exposure and impact | Treatment and review trigger |
| --- | --- | --- |
| RISK-001 | The model and tests use synthetic MQB devices. Their gateway discovery and addressing assumptions may differ from the first real-car target, the Q3 8U. A scan could miss modules or use an unsuitable request path. | Compare a Q3 reference scan or trace against the proposed discovery path before implementing real-car coverage. Use synthetic fixtures that reflect the confirmed cases. |
| RISK-002 | The probe treats a timeout as a silent address. The transport can report an unconfirmed transmit as a timeout too, which could hide a connection problem behind missing modules. | Distinguish transmit confirmation from a confirmed send with no reply during the first adapter bench test. [Probe implementation][probe] |
| RISK-003 | The simulator echoes sends and returns deterministic responses. Passing tests do not establish cabling, adapter, or real-module behavior. | Validate the chosen adapter on a bench, then compare an explicitly approved read-only scan of the parked Q3 against a reference tool. C-03 applies. |

[probe]: https://github.com/Dezoxy/axlescribe/blob/main/src/scan.rs
