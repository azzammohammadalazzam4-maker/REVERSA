# Known Limitations

Read this before using REVERSA on data you cannot recreate.

## Observation

1. Polling can miss a change that is created and reverted between two scans.
2. Changes made while the monitor is not running are not recorded. A later
   `monitor start` records the new state, not the missing history.
3. Symlinks are skipped. Files inside a symlinked directory are not observed.
4. Rename and move detection is inferred from matching content hashes in one
   scan round. A rename plus an edit in the same round appears as a delete and a
   create.
5. Resource identity is path-based. A rename starts a new resource key.
6. Very large files are hashed on every change with no incremental hashing.
7. Only regular files under the watched roots are observed. Databases,
   registries, and remote state are out of scope.

## Storage

8. No encryption at rest.
9. No quota and no retention policy. The store grows with every distinct
   version.
10. Garbage collection is not implemented. `storage status` reports
    unreferenced objects and deletes nothing.
11. Objects are verified on read, but there is no background scrub.

## Recovery

12. A single plan restores one resource. A batch captures a whole folder at one
    sequence number, but it is a set of independent per-file plans, not one
    atomic transaction.
13. In-place recovery replaces a file with a rename. On Windows this can fail if
    the file is open in another program; the failure is reported and nothing is
    half-written.
14. Partial multi-file recovery cannot be rolled back perfectly. Execution
    stops at the first failure and the journal records what completed.
15. There is no UI. Recovery needs a plan id and an explicit `--yes`.

## Operations

16. One writer per home directory is enforced by a lock file. The lock is
    mutual exclusion between cooperating processes, not a security boundary.
    Stale detection uses file age, not process liveness.
17. No installer and no signed release exist.
18. No benchmark has been run, so no performance claim is valid.
19. The test suite has not been executed in the recording environment because
    Windows Application Control blocks new binaries.
20. The desktop interface passes `tsc` but its production bundle and its Tauri
    host are not built. It shows an honest offline state.
21. Batch recovery is not atomic. A failure stops the run and later files stay
    unchanged, but completed files are not rolled back.
