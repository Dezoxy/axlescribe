# car-scan architecture

`car-scan` is a local Rust diagnostic scanner. Today it discovers modules,
reads identification and reads diagnostic trouble codes (DTCs) from an
in-process MQB simulation. The first real-car target is the 2013 Audi Q3
8U on macOS. Target milestones and open design choices live in the
[roadmap](../../ROADMAP.md).

This documentation uses the `development-base` layout, including its
shared view styles, Structurizr workspace fragments and ADR format.

## Reading paths

- **Overview.** Start with [scope and current behavior](overview/01-car-scan.md)
  and open `SystemContext` in the workspace.
- **Implementation.** Open `ScanComponents` and read [constraints](requirements/constraints.md)
  and [the simulator and frame guard decision](decisions/0001-simulator-and-frame-guard.md).
- **Hardware readiness.** Read [trust boundaries](security/trust-boundaries.md),
  [architecture risks](risks/architecture-risks.md) and the
  [roadmap](../../ROADMAP.md).

## Model and viewer

[workspace.dsl](workspace.dsl) is the entry point. Structurizr reads
fragments from [model/](model/), documentation sections from
[overview/](overview/), and decisions from [decisions/](decisions/).
The model represents the current simulated build.

To validate from the repository root, use the same Structurizr image version
as `development-base`. The container reads the architecture directory and
has no network access during validation.

```bash
docker run --rm --network none -v "$PWD/docs/architecture:/w:ro" \
  structurizr/structurizr:2026.09.19 validate -workspace /w/workspace.dsl &&
docker run --rm --network none -v "$PWD/docs/architecture:/w:ro" \
  structurizr/structurizr:2026.09.19 inspect -workspace /w/workspace.dsl \
  --severity error,warning
```

Documentation and ADRs are attached to the workspace. Its two per-system
documentation checks are explicitly ignored in the model.

To browse the workspace locally, start the viewer with a temporary copy.
It can write layout state there. Open [localhost:8080](http://localhost:8080).

```bash
architecture_preview="$(mktemp -d)"
cp -R docs/architecture/. "$architecture_preview/"
docker run --rm -p 127.0.0.1:8080:8080 \
  -v "$architecture_preview:/usr/local/structurizr" \
  structurizr/structurizr:2026.09.19 local
```

## View register

| Key | Audience and question | Scope and omissions | Evidence and update trigger | Visual review |
| --- | --- | --- | --- | --- |
| SystemContext | Operator. What can I run today? | Operator and local scanner. The simulated car is inside the scanner. | [CLI entry point](../../src/main.rs). Update when users, scope or external systems change. | Reviewed using the pinned renderer |
| Containers | Engineer. What application does the operator run? | One local CLI process. Internal modules appear in `ScanComponents`. | [CLI entry point](../../src/main.rs). Update when another process or store is added. | Reviewed using the pinned renderer |
| ScanComponents | Engineer. How does a diagnostic request reach a simulated module? | One process and its outbound request path. The overview explains responses and failure behavior. | [Scan entry](../../src/scan.rs), [guard](../../src/guard.rs), [virtual bus](../../src/vbus.rs) and [simulator](../../src/sim.rs). Update when responsibilities or paths change. | Reviewed using the pinned renderer |

## Decision records

- [0001 Start with simulation and guard outgoing frames](decisions/0001-simulator-and-frame-guard.md)
- [ADR template](templates/adr.md). Add numbered records under `decisions/`
  and link them here. Keep the directory limited to importable ADRs.
