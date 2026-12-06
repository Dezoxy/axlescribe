# Contributing

This is a small project with one maintainer. Issues and pull requests are
welcome; an issue first is kinder to both of us for anything larger than a
fix, because some changes need the owner's decision before any code.

## What needs a decision first

- **Anything that widens what a scan transmits.** The tool is read-only by
  rule. `src/guard.rs` refuses frames outside the
  [request allowlist](docs/diagnostics.md#what-a-scan-sends), and
  `tests/readonly.rs` checks the frames independently. A new service, a new
  address range or a write of any kind starts as an issue.
- **A new or updated crate.** Say in one line why it is needed.
- **A hardware adapter.** None is supported yet. The first one changes
  what "it works" means here, so it is designed in the open first.
- **A change to `.claude/`, `CLAUDE.md` or `.github/`.** The hooks run on
  the maintainer's machine and the harness is a copy from elsewhere, so
  it starts as an issue.

## Rules a change must keep

1. **Synthetic data only.** No real VIN, fault list or CAN recording in a
   tracked file, an issue or a pull request: they are personal data, and
   this repository is public. Simulated values say `SIM`. Recordings of
   your own car belong in `captures/`, which git ignores.
2. **No secrets.** The tool needs none.
3. **Say what is true.** The capability table in the README labels each
   item implemented, simulated, not started or out of scope. "Works"
   means "against the simulation" until a real car says otherwise, and
   the addresses and identifiers in `src/modules.rs` and `src/ident.rs`
   are unconfirmed.
4. **Keep the diff tight.** No refactors, reformatting or renames beside
   the change.

## Before you open a pull request

Branch from `main`; do not stack one pull request on another. Run the
three local checks, which the Linux `rust` CI job also runs:

```bash
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

CI pins the compiler version in `.github/workflows/ci.yml`. A newer local
compiler may lint differently. The other required checks on `main` are
`secret scan`, `coverage`, `macOS tests` and `workflow lint`. The coverage job
requires at least 90% source line coverage and publishes a job summary and
LCOV. GitHub Actions requires full-length commit SHAs for action references.

Add a test with a behaviour change. `tests/misbehaving.rs` shows how to
script a module that refuses, answers badly or goes quiet.

Pull requests are squash-merged: the title and description become the
commit's message, so write them as the record of the change. Commit
titles follow `<type>: <description>` with one of `feat`, `fix`,
`refactor`, `docs`, `test`, `chore`, `perf`, `ci`.

## Security

Report a vulnerability privately; see [SECURITY.md](SECURITY.md).

## Licence

By contributing you agree that your contribution is licensed under the
[MIT licence](LICENSE) of this project.

## Working with an AI agent

For Codex, [AGENTS.md](AGENTS.md) gives the project instructions. The
project skills are under `.agents/skills/` and the optional custom agents
are under `.codex/agents/`.

[CLAUDE.md](CLAUDE.md) is the instruction file agent sessions read here,
and `.claude/` holds the hooks, agents and rules they run with. Opening
the repository in Claude Code runs the hooks in `.claude/hooks/` on every
Bash and Edit call; CLAUDE.md says what they need and where they keep
state. The same rules apply to a change whoever, or whatever, wrote it.
