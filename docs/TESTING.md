# Testing

## Commands

```bash
cargo check --workspace --all-targets
cargo test --workspace
cargo clippy --workspace --all-targets
cargo fmt --all -- --check
```

## What the tests cover

| File | Coverage |
| --- | --- |
| `src/hash.rs` | NIST vectors, streaming equals one-shot, hash shape |
| `src/time.rs` | Epoch, known instants, leap day |
| `src/model.rs` | Record round-trip with tabs, percent escapes, bad input |
| `src/store.rs` | Put/get, dedup, corrupted object, malformed digest |
| `src/graph.rs` | Parent and same-resource edges, no timestamp inference |
| `tests/engine.rs` | Baseline, modify, rename, delete, plan, recover, integrity, reload |
| `tests/batch.rs` | Folder batches, config round-trip, gc safety, second writer refused |
| `src/lock.rs` | Second acquire refused, release allows a new lock |

## Frontend

```bash
cd frontend
npm install
npm run typecheck     # tsc --noEmit
npm run build         # also runs vite build
```

`typecheck` passes. `vite build` fails before bundling because Windows blocks
Rollup's native module (`ERR_DLOPEN_FAILED`, `os error 4551`). No bundle exists.

## Recovery invariants asserted by `tests/engine.rs`

- The restored file matches the selected version byte for byte.
- A file with no plan operation is not copied into the destination.
- Safe-destination mode leaves the original file unchanged.
- Recovery without approval writes nothing.
- A renamed file is classified as `Renamed` with confidence 85.
- A tampered object is reported as corrupted.

## Recorded result of the last run

`cargo check --workspace --all-targets` passed.

`cargo test --workspace` compiled the test binaries but could not execute them:
Windows Application Control blocked the process with
`os error 4551`.

**No test has been executed in this environment.** Do not report a passing test
run until one is. Before any release, run the suite on a machine where binaries
can execute and record the output in `CHANGELOG.md`.
