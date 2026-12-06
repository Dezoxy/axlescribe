## Trust boundaries

### Sending frames

The scan function wraps its adapter in `ReadOnly`. The guard verifies every
outgoing frame before forwarding a batch. It checks CAN frame type, the
allowed address range and the permitted service. A rejected frame stops the
batch. The [request table][requests] owns the exact service list. These
controls support C-01 in the current scanner. A future adapter must preserve
the path and satisfy the approval requirements in C-03.

Extended diagnostic mode may change a module's behavior for the session.
The CLI keeps it off by default. Its opt-in setting lets the scan request
that mode when a module refuses a read without it. Simulated clearing
changes only the in-process fixture state after guarded reads and
confirmation. Live clearing requires approval for a separate operation
and transmit policy.

### Reading USB identity

The macOS probe matches one USB device by VID and PID and treats the
descriptor returned by the OS as untrusted. Its only device request is
the standard USB device descriptor read. The probe path ends at USB
identity and is independent of the simulator's guarded CAN path.

### Receiving frames and handling reports

Treat response bytes as untrusted. The scan records refused and failed reads
separately from decoded results. Formatting those results does not make an
unknown fault list empty. The simulation tests include malformed and silent
responses.

The current simulator emits invented values to the local terminal. Imported files are untrusted and bounded to 16 MiB. The importer
rejects unexpected control characters and prints available identifiers.
Exported files and redirected output may contain a VIN, license plate and
fault data. Use the private captures directory for real reports. The printable
HTML preview treats imported values and the optional local workshop name as
text and embeds its print stylesheet. C-02 covers the
boundary between private captures and public project artifacts. Phone access
and any network exposure remain decisions for the local web app milestone.

The clearing journal records local simulated evidence. The inspector
reads the snapshot and valid journal prefix without resuming the run.
This evidence does not authorize actions or establish the state of a new
simulator instance.

[requests]: https://github.com/Dezoxy/axlescribe/blob/main/docs/diagnostics.md#what-a-scan-sends
