# API Reference

## CLI

Every command accepts `--json` for machine output and `--home <dir>` to select a
REVERSA home. Global exit codes:

| Code | Meaning |
| --- | --- |
| 0 | Success |
| 1 | Runtime error or failed recovery |
| 2 | Usage error |
| 3 | Conflict, stale plan, or blocked plan |
| 4 | Integrity failure |

### Commands

```text
reversa status
reversa watch add <path> | list | remove <id>
reversa monitor start [--interval <ms>] [--ticks <n>] | stop | status
reversa history [--resource <filter>] [--limit <n>]
reversa resources
reversa inspect <event-id | resource | filename>
reversa plan --resource <key> --target <event-id>
reversa plan --watch <watch-id> --target <event-id>
reversa plan show <plan-id>
reversa plan list
reversa plan batch list
reversa recover <plan-id> --dest <dir> --yes
reversa recover --batch <batch-id> --dest <dir> --yes
reversa recover <plan-id> --yes --in-place
reversa verify
reversa storage status
reversa gc [--yes]
reversa config show
reversa config set <key> <value>
reversa doctor [--export <file>] [--redact]
```

## Persisted record formats

Format version 1. One record per line. Fields are separated by a tab and
percent-encoded (`%` as `%25`, tab as `%09`, LF as `%0A`, CR as `%0D`).

### `metadata/events.tsv`

13 fields:

```text
id  seq  kind  resource  path  prev_hash  new_hash  prev_path
ts_ms  origin  confidence  reversibility  parent
```

`kind`: `created`, `modified`, `deleted`, `renamed`, `moved`,
`metadata-changed`, `restored`, `verified`.
`reversibility`: `reversible`, `compensatable`, `irreversible`, `unknown`.
Empty optional fields are empty strings.

### `metadata/watches.tsv`

```text
watch_id  absolute_path  added_ms
```

### `metadata/plans/<plan-id>.plan`

```text
id            <plan id>
created       <unix ms>
resource      <resource key>
target-hash   <sha256>
target-event  <event id>
target-ts     <unix ms>
note          <text>          (zero or more)
conflict      <resource>  <kind>  <detail>
missing       <sha256>
op            <resource> <relative path> <absolute path> <target hash>
              <current hash or empty> <exists 0|1> <bytes> <reversibility>
```

A plan is advisory. Execution rebuilds it from the event log and refuses a
mismatch.

### `metadata/journal.tsv`

```text
recovery-start  <plan-id>  <destination>  <unix ms>
checkpoint      <plan-id>  <resource>  <sha256>  <bytes>
restored        <plan-id>  <resource>  <destination-path>  <sha256>
recovery-end    <plan-id>  <status>  <restored>  <failed>
```

### `metadata/verifications.tsv`

```text
started_ms  checked  valid  missing  corrupted  finished_ms
```

### `metadata/config.tsv`

```text
key  value
```

Keys: `quota-bytes`, `retention-days`, `interval-ms`, `default-destination`,
`language`. Unknown keys are preserved.

### `metadata/batches/<batch-id>.batch`

```text
id            <batch id>
watch         <watch id>
target-event  <event id>
target-seq    <sequence number>
created       <unix ms>
plan          <plan id>     (one line per plan)
```

A batch is a set of per-resource plans captured at one sequence number. Files
created after that number are excluded.

### Writer lock

`metadata/writer.lock` holds `pid`, `started`, `purpose`. A lock older than 30
minutes is replaced with a warning.

## Rust API

```rust
use reversa_core::store::Store;
use reversa_core::meta::Meta;
use reversa_core::{plan, recovery};

let store = Store::open("C:/Users/me/.reversa")?;
let (meta, warnings) = Meta::load(&store)?;
let built = plan::create(&store, &meta, "w1:notes.txt", "ev-000004")?;
plan::save(&store, &built)?;
let mut live = Meta::load(&store)?.0;
let report = recovery::execute_to_destination(
    &store, &mut live, &built, std::path::Path::new("C:/restore"), true,
)?;
```

Stability: `0.1.x` is pre-release. Records and function signatures may change
until `1.0.0`. Breaking changes go in `CHANGELOG.md`.
