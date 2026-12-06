<!-- The title: what is true after the merge, as one sentence. A squash
merge takes the title and this description as the commit's message, so
this is the record of the change. Delete these comment blocks before the
merge. -->

## What

<!-- What changed, by area, and why. -->

## Decisions

<!-- Each decision that was the owner's, in the owner's words; each you
took alone, with the alternative you rejected. -->

## Evidence

<!-- What each check printed and its exit status; name what was not run.
"Works" means "against the simulation" unless a real car said otherwise. -->

- [ ] `cargo fmt --check` passes
- [ ] `cargo clippy --all-targets -- -D warnings` passes
- [ ] `cargo test` passes
- [ ] Nothing new is transmitted, or `src/guard.rs` and
      `tests/readonly.rs` changed together and the owner decided it
- [ ] No real VIN, fault list or CAN recording in the diff or in this
      description
- [ ] The capability table in README.md still says what is true

## Left open

<!-- What this change did not do; "nothing" when nothing. -->
