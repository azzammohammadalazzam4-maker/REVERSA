# Architecture

## Layers

| Layer | Module | Responsibility |
| --- | --- | --- |
| 1 Observation | `scan` | Walk watched roots, read size and mtime, hash files |
| 2 Event processing | `watch` | Compare snapshots, classify differences, suppress duplicates |
| 3 State storage | `store` | Immutable content objects keyed by SHA-256 |
| 4 Dependency analysis | `graph` | Confirmed edges between events |
| 5 Planning | `plan` | Target selection, conflicts, preconditions |
| 6 Execution | `recovery` | Journaled restore, checkpoints, revalidation |
| 7 Verification | `integrity` | Re-hash stored and restored content |
| 8 Presentation | `reversa-cli` | Human and JSON output |

Each layer is a module with a documented public API. `reversa-core` has no
dependency on the CLI, so a desktop host can call the same functions.

## Layout on disk

```text
<home>/
  objects/<aa>/<sha256>      immutable content objects
  tmp/                       in-flight writes, emptied on open
  metadata/
    events.tsv               append-only event log (source of truth)
    watches.tsv              watched roots
    journal.tsv              recovery and checkpoint journal
    verifications.tsv        integrity runs
    plans/<plan-id>.plan     saved plans
    monitor.stop             stop flag for a running monitor
```

The index is rebuilt from `events.tsv` at every start. A crash can therefore
never leave the index ahead of the evidence. A torn final line is skipped and
reported, not guessed at.

## Storage model

An object is stored under `objects/<first two hex chars>/<full digest>`.

Creation: write temp, flush, hash the temp file, compare with the expected
digest, then rename into place. A published object is never modified. Reading
always re-hashes and refuses to return bytes that do not match the name.

The store is content-addressed, so identical versions of different files cost
one object.

## Observation model

Phase 1 polls. Polling was chosen over native notifications because a polling
scan cannot overflow an event queue and cannot silently drop events while the
process is not running.

Cost: a change that is created and reverted between two scans is not observed.
The scan interval is currently fixed by the CLI (`--interval`, default 1000 ms).

Duplicate suppression: an unchanged size and mtime keeps the previous hash and
produces no event. A changed file is hashed again, so a metadata-only change
still produces an event, though the hash may repeat.

Limits that are documented rather than hidden:

- A file that changes between the scan and the read produces a warning and is
  retried on the next round.
- Symlinks are skipped. Following them could read data outside the watched root.
- Permission errors are reported per path and do not stop the scan.
- Renames are inferred by matching a deletion and a creation with the same
  content hash in the same round. The event keeps both paths and confidence 85.

## Identity

A resource key is `<watch-id>:<root-relative path>` with forward slashes. This is
a path-based identity. A rename therefore starts a new resource key and links to
the previous one through `prev_path` and `parent`.

A stronger identity (filesystem file id plus recorded metadata) is planned for
Phase 3. It is not implemented, and the code does not pretend otherwise.

## Concurrency

One writer process per home directory, enforced by `metadata/writer.lock`. The
monitor and recovery both take the lock before writing the event log. A second
process gets a conflict error naming the holder. A lock older than 30 minutes is
replaced with a warning; liveness is not checked.

The lock is mutual exclusion between cooperating processes. It is not a security
boundary against another user with write access to the home.

## Folder batches

`plan --watch w1 --target ev-000042` writes one plan per resource as it stood at
that sequence number, plus a batch index file. Restoring a batch
(`recover --batch ...`) revalidates and executes each plan in order. A failure
stops the run.

A batch is a set of independent plans, not one atomic transaction. That limit is
stated in the recovery report and in `KNOWN_LIMITATIONS.md`.

## Garbage collection

An object is a deletion candidate only when no event, plan, journal line, or
verification record mentions it, retention is enabled, and the object is older
than the retention window. The CLI defaults to a dry run; deletion needs `--yes`,
rechecks the reference set, and journals every removal.

## Error handling

All errors use `reversa_core::Error`. Recovery failures stop the run, keep the
journal, and mark the report `failed`. A partial restore never reports
`completed`.
