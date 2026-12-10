# Implementation Status

Short, factual view of the code that exists.

## Crates

### `reversa-core`

| Module | Exists | Public API |
| --- | --- | --- |
| `hash` | Yes | `hash_bytes`, `hash_file`, `hash_reader`, `Sha256`, `check_hash` |
| `json` | Yes | `escape`, `string`, `Object`, `strings` |
| `time` | Yes | `now_ms`, `format_iso`, `system_time_to_ms` |
| `model` | Yes | `Event`, `EventKind`, `Reversibility`, `Version`, record encoding |
| `store` | Yes | `Store::open`, `put_file`, `put_bytes`, `get_bytes`, `copy_object_to`, `stats`, `clean_temp` |
| `meta` | Yes | `Meta::load`, `record`, `latest`, `versions_for`, `resources`, `add_watch`, `remove_watch` |
| `scan` | Yes | `scan_root`, `relative_key` |
| `watch` | Yes | `Monitor::new`, `prime`, `tick`, `run` |
| `graph` | Yes | `Graph::build`, `children_of`, `later_changes` |
| `plan` | Yes | `create`, `save`, `load`, `list`, `revalidate`, `Plan`, `Conflict` |
| `recovery` | Yes | `execute_to_destination`, `replace_original`, `journal` |
| `integrity` | Yes | `verify_all`, `record`, `IntegrityReport` |
| `config` | Yes | `Config::load`, `save`, `set`, `over_quota`, `describe` |
| `lock` | Yes | `WriterLock::acquire`, `release` |
| `gc` | Yes | `references`, `collect` |

### `reversa-cli`

Commands: `status`, `watch`, `monitor`, `history`, `resources`, `inspect`,
`plan` (single, folder batch, show, list), `recover` (single, batch, in-place),
`verify`, `storage`, `gc`, `config`, `doctor`, `version`, `help`. JSON output
for every read command and for recovery.

### `reversa-bench`

Measures creation, scan, hash, ingest, plan, optional recovery, and verify. It
compiles and has never been run.

### `frontend/`

React 18 + TypeScript + Vite. Nine screens, design tokens, dark and light
themes, English and Arabic with RTL, typed command contract, honest offline
state. `tsc --noEmit` passes. `vite build` is blocked by the same policy that
blocks binaries.

## Deliberate gaps

- No SQLite. An unindexed text log is the store. Reason: build environment.
- No native filesystem notifications. Polling only.
- A batch is not an atomic transaction.
- No Tauri host, so the interface cannot talk to the engine yet.
- No desktop, SDK, benchmarks, encryption, or localisation.
- No lock between writer processes.
