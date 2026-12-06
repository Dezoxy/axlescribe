# VCDS feature scope for AxleScribe

The starting point is the owner's 2013 Audi Q3 8U, Mac, HEX-V2 and Badrax
pack. The [roadmap](roadmap.md) already includes whole-car fault reading,
opening exported scans, three user interfaces, and later clearing faults on
selected modules. Each live operation needs validation on the target
controller and adapter.

## Owner decisions

These are product scope decisions from 6 December 2026. Features marked
“later” have no scheduled release. The Q3 report baseline and hardware
milestones remain the starting point.

| Decision | Scope chosen for AxleScribe |
| --- | --- |
| 1. Controller selection | Show the installed-module list and allow manual logical-address selection. |
| 2. Fault detail | Show descriptions, status and available freeze frames. Include lookup of the faults a controller supports. |
| 3. Advanced identification | Include hardware, software, subsystem and calibration identifiers where the controller provides them. |
| 4. Reports | Save, copy, print and compare scans locally, alongside the planned Badrax report import. |
| 5. Live measurements | Include named measurements, grouped measuring blocks and legacy single readings. |
| 6. Measurement logs | Record CSV, display graphs and gauges, and replay saved logs. |
| 7. Performance tools | Include high-rate logging where supported. Exclude acceleration timing. |
| 8. Generic OBD-II | Include read-only emissions diagnostics covering readiness, live data, freeze frames, current, pending and permanent DTCs, monitor results and vehicle information. |
| 9. Emissions service functions | Display readiness. Exclude generic emissions-code clearing and guided readiness procedures. The previously selected VW module-clearing milestone remains in scope. |
| 10. Service reminders | Read oil and inspection intervals first. Plan service-reminder resets later. |
| 11. Channel maps | Read and export measurement and adaptation channel maps for offline comparison. |
| 12. Adaptations | Plan reading, editing and restoring adaptation values, including long adaptations. |
| 13. Coding | Plan viewing, decoding, comparing and editing short and long controller and subsystem coding. Include a long-coding helper. |
| 14. Gateway installation list | Read the installation list during discovery. Plan editing it later for supported vehicles. |
| 15. Basic Settings | Plan selected guided calibration and relearn procedures. Individual procedures remain to be chosen. |
| 16. Output Tests | Plan selected actuator tests. Individual actuators and supported controllers remain to be chosen. |
| 17. Protected functions | Display access restrictions and hand off to an authorized tool for Login/Coding II, Security Access, legacy PIN/SKC and SFD workflows. |
| 18. Specialist diagnostics | Plan MOST optical-bus diagnostics, battery history, older EDC15/16 ECU mileage readings and the legacy TDI timing graph wherever each is compatible. |
| 19. Transport mode | Plan switching vehicle shipping/storage mode later on supported vehicles. |
| 20. Wider vehicle support | Track K-line vehicles, dual-ECU configurations, Crafter/LT3 and newer DoIP/HEX-NET families. Prioritize after the Q3 according to available vehicle evidence. |
| 21. Adapter tools | Include cable testing, voltage where available, versions, local debug export, benchmarking and expert protocol timing controls. |
| 22. Workshop and account features | Include local preferences, version information, workshop identity, branded reports and app update checks. Use vendor utilities for firmware, registration and licensing. |

## Desktop VCDS inventory

The comparison covers publicly documented desktop feature families as of
6 December 2026. The installed pack uses VCDS 24.7.1. The published desktop
release is 26.9.0. Availability depends on release, vehicle, controller,
interface and authorization. Vehicle-specific repair procedures are grouped
under their underlying functions. [Manual index][manual] · [Function chart][chart] ·
[Desktop release][release] · [Q3 evidence](q3-coverage.md)

| Area | Documented capabilities and relevance to AxleScribe |
| --- | --- |
| Discovery and selection | Auto-Scan, chassis detection, custom chassis lists, gateway installation list, module finder, manual address selection, opening and closing controller sessions. A listed Q3 controller can remain unread. [Auto-Scan][autoscan] |
| Identification and faults | Controller and subsystem identity, advanced identification, DTC descriptions and status, supported DTC list, freeze-frame conditions, single-controller and whole-car clearing. [Manual index][manual] |
| Reports | Save, copy and print results. A local comparison of successive scans is a proposed AxleScribe addition. [Auto-Scan][autoscan] |
| Measurements and logging | Legacy single readings, grouped measuring blocks, named advanced values, selectable signals, high-rate logging on supported modules, CSV logs, replay, graphs, gauges and acceleration timing. [Function chart][chart] · [Desktop plug-ins][release] |
| Emissions | Generic OBD-II modes 01–07, 09 and 0A cover sensor readings, readiness, freeze frames, current/pending/permanent faults, clearing, monitor results and vehicle identification. Emissions clearing resets readiness. VAG guided readiness routines are a separate operation. [Generic OBD-II][obd] · [Function chart][chart] |
| Maintenance and tests | Oil/inspection reminder reads and resets, basic settings and recalibration, sequential or selective actuator tests, and transport mode for vehicle storage or shipping. Available routines vary by controller. [Manual index][manual] |
| Configuration | Short and long coding, subsystem coding and the long-coding helper, gateway installation-list edits, adaptation and long adaptation, channel maps for measurements and adaptations, and supported raw adaptation backup/restore. Exporting a map is a read operation. Restoring it writes settings. [Coding][coding] · [Channel maps][maps] · [Release history][history] |
| Protected access | Login/Coding II, legacy PIN/SKC entry, Security Access, and authorized SFD workflows on supported platforms. Ross-Tech documents online SFD for version 26.9 or later. [Manual index][manual] · [SFD service][sfd] |
| Specialist diagnostics | MOST optical-bus diagnosis, battery history on supported controllers, mileage readings from certain EDC15/16 engine ECUs, and the timing graph for supported older TDI engines. [Function chart][chart] · [Release history][history] |
| Vehicle and interface coverage | K-line including dual K-line, CAN, dual-ECU configurations, LT3/Crafter functions, and DoIP or Wi-Fi with compatible interfaces. Protocol and function coverage must be tracked separately. [Function chart][chart] · [Crafter coverage][crafter] · [Release history][history] |
| Setup and support | Interface test, power and ignition voltage where available, connection benchmark, communication settings, debug logs and support export/upload. Options cover workshop identification, printing, display and update checks. Vendor utilities handle interface configuration, firmware and registration. [Options][options] · [Applications][applications] |

[manual]: https://www.ross-tech.com/vcds/tour/main_screen.php
[chart]: https://wiki.ross-tech.com/wiki/index.php/Functions
[release]: https://www.ross-tech.com/vcds/download/current.php
[history]: https://www.ross-tech.com/vcds/revisions.php
[autoscan]: https://www.ross-tech.com/vcds/tour/autoscan.php
[obd]: https://www.ross-tech.com/vcds/tour/obd-2.php
[coding]: https://www.ross-tech.com/vcds/tour/recode_screen.php
[maps]: https://www.ross-tech.com/vcds/tour/controller-channels-map.php
[sfd]: https://www.ross-tech.com/vcds/tour/sfd-online.php
[crafter]: https://www.ross-tech.com/vcds/tour/LT3.php
[options]: https://www.ross-tech.com/vcds/tour/option_screen.php
[applications]: https://www.ross-tech.com/vcds/tour/applications_screen.php
