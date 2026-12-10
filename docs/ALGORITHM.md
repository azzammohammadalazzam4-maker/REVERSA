# Algorithm Notes: Causal State Reconstruction

## Honest framing

`Causal State Reconstruction` (CSR) is the name REVERSA uses for its recovery
model. It is **not** presented as a novel scientific result. It combines
established techniques:

- content-addressed storage (Git, Nix, CAS systems),
- append-only event logs and event sourcing,
- dependency graphs over recorded events,
- three-way comparison used by merge and patch tools.

What REVERSA adds is the packaging: a local, application-agnostic record plus a
planner that separates "changes that depend on the target resource" from
"unrelated later changes", and refuses to act when evidence is missing.

No literature review has been written yet. Until it exists, do not claim novelty
in publications or interviews.

## State model

A resource version is identified by its content digest. An event records:

```text
id, seq, kind, resource, path, prev_hash, new_hash, prev_path,
timestamp, origin, confidence, reversibility, parent
```

Timestamps are stored but never used alone to order events. Ordering uses `seq`,
which the single writer assigns monotonically.

## Reconstruction procedure (implemented)

1. Select a target event for one resource.
2. Read its `new_hash`. Refuse if absent (a deletion has no content).
3. Resolve the object in the store. If missing, mark the plan `blocked`.
4. Compare the recorded current hash with the actual file hash on disk.
5. Collect later events on the same resource. Any later event is a potential
   conflict, not an automatic failure.
6. Emit a plan with operations, conflicts, notes, and byte size.
7. On execution: revalidate, restore into a new destination, hash the result.

## What "preserving unrelated changes" means here

Restoring into a new destination copies only the selected resource. Every other
current file stays in place by construction. This is stronger and simpler than
reverting a shared tree, and it is the default for that reason.

In-place replacement is a separate, explicit mode. It writes only the selected
resource, after storing a checkpoint of its current bytes.

## Conflicts (implemented)

| Kind | Meaning |
| --- | --- |
| `changed-after-target` | Later recorded events touch this resource |
| `deleted-after-target` | The file is gone from disk |
| `changed-outside-monitor` | Disk content differs from the last recorded version |
| missing object | Historical content is not in the store (plan is blocked) |

## Reversibility classes

| Class | Meaning in REVERSA |
| --- | --- |
| Reversible | Content is stored, so the previous bytes can be reproduced |
| Compensatable | The action is outside the filesystem, so no content object exists |
| Irreversible | Nothing recorded can undo it |
| Unknown | Evidence is insufficient; the UI must not guess |

Phase 1 only produces `Reversible` (content stored), `Unknown` (content missing),
and leaves the other two classes for integrations that can justify them.

## Complexity

- Scan: `O(files + bytes)` with `O(1)` per-file memory during hashing.
- Dedup lookup: `O(1)` per object by path.
- History query: `O(events)` linear scan; indexed lookup is future work.
- Plan: `O(events on one resource)`.

These are asymptotic statements, not measurements. No benchmark has been run.

## Open questions

- Multi-resource plans with partial ordering.
- Directory-level rename detection without content hashing.
- Bounded-memory graph storage for very large histories.
- How to distinguish "temp file churn" from meaningful versions without hiding
  real changes.
