# Security policy

AxleScribe reads saved diagnostic reports and runs a simulated scan locally.
An imported file is untrusted input. Its text and JSON output contain
available vehicle identifiers. Keep real outputs private.

## Reporting a vulnerability

Report it privately through GitHub: **Security** tab, then **Report a
vulnerability**. Please do not open a public issue. Expect an answer within
a week.

In scope: the code, the CI workflows and anything that could leak a secret
or let a guardrail be bypassed. Two guardrails matter most here:

- **The read-only guard** (`src/guard.rs`). A scan may transmit only the
  requests in the [diagnostic reference](docs/diagnostics.md#what-a-scan-sends).
  A way to make it transmit anything else, or to a broadcast address, is a
  vulnerability, whatever the code above the guard asked for.
- **Parsing what a module answers.** Bytes from the bus are untrusted. An
  answer that crashes the scan, or makes the report state something the car
  did not say (an unread fault list shown as "none", for example), is in
  scope.

Out of scope: what a car does with a permitted request. The tool has not
been tried on a real car. The unconfirmed module addresses and identifiers
are documented in the [diagnostic reference](docs/diagnostics.md#how-it-works).
Also out of scope are the gaps the agent command guard lists in its own
header (`.claude/hooks/guard-bash.sh`): it is a regex guard for agent
sessions, not a security boundary, and it says so.

## Secrets

The repository holds no secrets, and the tool needs none at run time. CI
runs gitleaks over every commit of every pull request, and GitHub's secret
scanning with push protection is enabled.

## Personal data

A VIN, a fault list or a CAN recording from a real car is personal data.
Do not put one in an issue, a pull request or a commit. If you find one in
the repository or its history, report it the same private way.
