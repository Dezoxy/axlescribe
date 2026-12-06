## Constraints

| ID | Constraint | Evidence |
| --- | --- | --- |
| C-01 | Every outgoing frame from an ordinary scan passes the explicit frame allowlist. Reject broadcast addressing and keep extended mode opt-in. | [Frame guard][guard] and [frame-spy tests][readonly] |
| C-02 | Use synthetic diagnostic data in public docs, tests, issues and PRs. Keep real VINs, fault reports and traces under the ignored `captures/` directory. | [Contribution rules][contributing] and [ignore rules][ignore] |
| C-03 | Vehicle communication runs in simulation. Saved-file import is offline. Get owner approval for a hardware adapter or a wider transmit policy, and separate confirmation before transmission on a real CAN bus. | [CLI][cli] and [project rules][rules] |

[guard]: https://github.com/Dezoxy/axlescribe/blob/main/src/guard.rs
[readonly]: https://github.com/Dezoxy/axlescribe/blob/main/tests/readonly.rs
[contributing]: https://github.com/Dezoxy/axlescribe/blob/main/CONTRIBUTING.md
[ignore]: https://github.com/Dezoxy/axlescribe/blob/main/.gitignore
[cli]: https://github.com/Dezoxy/axlescribe/blob/main/src/main.rs
[rules]: https://github.com/Dezoxy/axlescribe/blob/main/AGENTS.md
