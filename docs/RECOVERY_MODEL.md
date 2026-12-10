# Recovery Model

## Plan lifecycle (implemented subset)

```text
draft -> ready | needs-review | blocked -> executing -> completed
                                                   \-> failed
```

`blocked` means a historical object is missing. `needs-review` means conflicts
were detected. Neither state can be executed without a new plan.

The full lifecycle in the directive (awaiting approval, verifying, cancelled,
completed with warnings) is represented by: stored plan status, the CLI
`--yes` gate, the report status, and the journal. A separate persisted state
machine is not implemented yet.

## Preconditions checked before writing

1. Explicit approval (`--yes`).
2. Plan is not blocked.
3. The plan matches a plan rebuilt from the event log.
4. Every target object exists in the store.
5. Current file hash equals the hash captured at planning time.
6. The destination does not contain the source resource.

Any failure aborts before a byte is written.

## Execution order

1. Create the destination directory.
2. Copy each object through a temporary file in the destination folder.
3. Hash the temporary file. On mismatch, delete it and fail.
4. Rename into place.
5. Hash the final file. On mismatch, mark the step failed and stop.
6. Append a journal line and a `Restored` event.
7. Report `completed` only if every step succeeded.

## In-place mode

`reversa recover <plan> --yes --in-place`:

1. Store the current bytes as a checkpoint object.
2. Write a `checkpoint` journal line.
3. Replace the file through a temporary file and rename.
4. Verify the new bytes.

If the checkpoint cannot be stored, nothing changes.

## Partial failure

A failure stops the run. Steps already completed stay completed and are listed
in the report and journal. Files not yet processed are untouched. REVERSA does
not promise a perfect rollback of multi-file recovery, because no such promise
can be kept across process and power failures.

## What is not reversible

- Deleted content that was never stored (monitoring was off).
- Changes made while REVERSA was not running and never reconciled.
- Any action outside the filesystem. REVERSA does not touch email, payments, or
  remote services.
