# Roadmap

Phases follow the project directive. A phase is complete only when its acceptance
tests pass on a machine that can execute them.

## Phase 0 - Audit and research: COMPLETE (documentation only)

- Empty directory audited.
- Toolchain limits recorded in `docs/PHASE0_AUDIT.md`.
- Architecture and persistence decisions written.

## Phase 1 - Working core: IMPLEMENTED, NOT VERIFIED AT RUNTIME

- Hashes, content store, scan, event log, history.
- Acceptance: real activity appears after real file changes.

Blocked by the Application Control policy in the recording environment. The code
compiles.

## Phase 2 - Recovery foundation: IMPLEMENTED, RUNTIME UNVERIFIED

- Target selection, conflicts, safe destination, checkpoint, verification.
- Folder batches, plan export not implemented, stale-plan refusal, writer lock.
- Missing: atomic multi-file execution and a UI-independent approval record.

## Phase 3 - Causal reconstruction: NOT STARTED

- Persisted graph, dependency analysis across resources, selective
  reconstruction, plan explanations.
- Requires the literature review that `docs/ALGORITHM.md` says is missing.

## Phase 4 - Desktop experience: INTERFACE WRITTEN, HOST MISSING

- React interface with design system and all planned screens: done, `tsc` passes.
- Tauri host: not started. The Rust dependencies it needs cannot build here, and
  new binaries cannot execute. The interface shows an honest offline state.
- Blocked: bundle build (Rollup native module) and runtime checks.

## Phase 5 - Developer infrastructure: NOT STARTED

- Rust and TypeScript SDKs, integration examples.

## Phase 6 - Reliability and release: NOT STARTED

- Security review, benchmarks, fault injection, installers, public beta.

## Immediate next steps

1. Move to a toolchain that can run binaries: install MinGW `binutils` (for
   `dlltool`) or the MSVC toolchain, and permit execution of built binaries.
2. Run `cargo test --workspace`; fix what it finds, starting with the SHA-256
   vectors.
3. Add the locking question to the design before running a monitor and a
   recovery at the same time.
4. Then Phase 3 graph persistence.
