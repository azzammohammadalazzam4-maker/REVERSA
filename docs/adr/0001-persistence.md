# ADR 0001: Persistence and dependency policy

- Status: accepted
- Date: 2026-12-10

## Context

The build environment for this repository is Windows with the
`x86_64-pc-windows-gnu` Rust toolchain. Two constraints were measured:

1. `dlltool.exe` is not installed. Crates that need it for import libraries
   (`windows-sys` and anything that pulls it in) fail to compile.
2. Windows Application Control blocks execution of newly created binaries with
   `os error 4551: An Application Control policy has blocked this file.`
   Build scripts and test binaries therefore cannot run.

Consequence: crates that use procedural macros (`serde_derive`, `clap` derive)
or build scripts cannot be built or verified in this environment. That includes
`rusqlite`.

## Decision

Phase 1 uses the Rust standard library only.

- Content hashing is implemented in `hash.rs` (SHA-256, FIPS 180-4) with NIST
  test vectors.
- Persistence is a tab-separated, percent-encoded, append-only text log.
- The CLI parses its own arguments.
- JSON is written by a small helper, never parsed.

## Consequences

Positive:

- The whole workspace compiles with no network access and no C toolchain.
- History is auditable with any text editor.
- No supply-chain surface for the core.

Negative:

- The directive asks for SQLite. Not using it is a deviation. It is recorded
  here instead of being hidden.
- A linear text log does not scale to millions of events as well as indexed
  SQLite. Query cost is currently linear.
- A hand-written hash implementation is a risk area. It has NIST vectors and
  streaming tests, but those tests could not be executed in this environment.
  This must be resolved before release.

## Exit plan

When a toolchain that can build and run test binaries is available:

1. Run `cargo test --workspace` and confirm the hash vectors.
2. Add `rusqlite` in a `reversa-index` crate for indexed queries, keeping the
   text log as the source of truth.
3. Keep the text log format versioned and documented in `docs/API.md`.
