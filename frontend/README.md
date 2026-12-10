# REVERSA desktop interface

React + TypeScript + Vite interface for REVERSA.

## Status

The interface is written against a typed command contract. The Tauri host that
implements those commands is **not built yet**, and it cannot be built on the
recording machine: Rust crates that Tauri needs cannot compile there (missing
`dlltool`, no C compiler), and new binaries cannot execute. See
`docs/adr/0001-persistence.md`.

Until that host exists, the interface runs in a browser and shows an honest
"engine not connected" state. It never shows sample data.

## Scripts

```bash
npm install
npm run dev        # http://127.0.0.1:1420
npm run typecheck
npm run build      # tsc --noEmit + vite build
```

## Command contract

Each command takes the listed arguments and returns the JSON shape that the CLI
already produces with `--json`. The host must call `reversa-core`, never shell
out to the CLI.

| Command | Arguments | Core call |
| --- | --- | --- |
| `status` | none | `Meta::load`, `Store::stats` |
| `history` | `limit`, `resource?` | `Meta::events` |
| `resources` | none | `Meta::resources` |
| `inspect` | `target` | `Meta::find` / `Meta::versions_for` |
| `watch_list` | none | `Meta::watches` |
| `watch_add` | `path` | `Meta::add_watch` |
| `watch_remove` | `id` | `Meta::remove_watch` |
| `monitor` | `action: start \| stop` | `Monitor::prime`, `Monitor::run` |
| `plan_create` | `resource`, `target` | `plan::create` + `plan::save` |
| `plan_show` | `planId` | `plan::load` |
| `plan_list` | none | `plan::list` |
| `recover` | `planId`, `destination`, `approve` | `recovery::execute_to_destination` |
| `verify` | none | `integrity::verify_all` |
| `storage` | none | `Store::stats` |
| `gc` | `confirm` | `gc::collect` |
| `config_show` | none | `Config::load` |
| `config_set` | `key`, `value` | `Config::set` + `Config::save` |
| `doctor` | none | CLI doctor checks |

Rules for the host:

- Validate every path argument before use.
- Never expose a command that writes without an explicit approval argument.
- Run long work off the UI thread and report progress.
- Return errors as strings the UI can show; do not leak file content.

## Localisation

English and Arabic ship with the interface. Arabic switches the document to
`dir="rtl"`; layout uses logical CSS properties, so it mirrors without a second
stylesheet.
