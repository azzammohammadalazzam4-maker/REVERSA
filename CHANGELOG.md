# Changelog

All notable changes are recorded here. Format: Keep a Changelog.
Versioning: semantic versioning once `1.0.0` exists.

## [0.1.0] - 2026-12-10

First implementation. Pre-release. Not production ready.

### Added

- Rust workspace: `reversa-core` library and `reversa` CLI.
- SHA-256 hashing with streaming support and NIST test vectors.
- Content-addressed object store: atomic publish, verified reads, dedup.
- Polling filesystem monitor with create, modify, delete, rename, and move
  classification, and baseline recording.
- Append-only event log with a rebuilt index and skipped-line reporting.
- Confirmed dependency graph builder (parent, same resource, rename origin).
- Recovery planning for one resource, with conflict detection and persistence.
- Recovery execution to a separate directory, with revalidation, journal, and
  hash verification.
- In-place recovery with a checkpoint of the current bytes.
- Integrity verification of every stored object.
- CLI with human and JSON output, meaningful exit codes, and `doctor`.
- Folder-level batches: one plan per file at one sequence number, restored in
  order with a stop on first failure.
- Single-writer lock with stale-lock detection.
- Local settings: quota, retention, poll interval, default destination,
  language.
- Conservative garbage collection with dry run and a retention requirement.
- Doctor export with optional path redaction.
- `reversa-bench` measurement harness (compiles, never run).
- React interface: nine screens, design tokens, light and dark themes, English
  and Arabic with RTL, typed Tauri command contract, honest offline state.
- Documentation set under `docs/` and `frontend/README.md`.
- CI workflow definition.

### Changed

- Persistence uses a tab-separated text log instead of SQLite, because the build
  environment cannot build `rusqlite`. See `docs/adr/0001-persistence.md`.

### Known issues

- Test binaries cannot execute in the recording environment (Application
  Control, `os error 4551`). Compilation is verified; runtime behaviour is not.
- The Tauri host is not built, so the interface cannot reach the engine.
- `vite build` is blocked by Application Control (Rollup native module).
- No SDK and no encryption yet.
