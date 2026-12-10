# Contributing

REVERSA handles user data. A change that can lose data is held to a higher bar
than a change that only affects output.

## Before you start

- Read `docs/ARCHITECTURE.md`, `docs/RECOVERY_MODEL.md`, and
  `KNOWN_LIMITATIONS.md`.
- Check `PROGRESS.md` for what is actually implemented.

## Rules

1. Do not add a dependency that the build environment cannot build. Read
   `docs/adr/0001-persistence.md` first.
2. Never weaken a safety check to make a test pass.
3. A new recovery path needs a test that proves it fails closed on stale state.
4. Do not report a feature as working unless you ran it.
5. Keep documentation matching the code. If a limit is real, document it.
6. No placeholder command that is documented as complete.

## Checks before a pull request

```bash
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets
cargo test --workspace
```

Report the output you actually saw. If a test cannot run in your environment,
say so in the pull request.

## Commit messages

One sentence on why the change exists. Keep the subject under 72 characters.

## Record formats

`docs/API.md` describes format version 1. A change to a persisted field needs a
version bump and a migration note in `CHANGELOG.md`.
