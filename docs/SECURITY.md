# Security and Privacy Model

## Scope

REVERSA reads files the user selected, stores their content locally, and writes
recovered copies where the user asks. It has no network code and no telemetry.

## Assets

1. User file content.
2. The local history log, which reveals file names and change times.
3. The content store, which holds copies of file content.

## Threats and current handling

| Threat | Handling | Residual risk |
| --- | --- | --- |
| Path traversal in a plan | Relative paths rejected if absolute or containing `..`; restore joins under the destination root | None known |
| Symlink escape | Symlinks are not followed or stored | A file replaced by a symlink between scan and read can still be read; the read is bounded but not atomic with the scan |
| TOCTOU during restore | Destination is checked, temp file is verified, rename is used | Another process can still race inside the destination folder |
| Corrupted object | Every read and restore re-hashes; mismatch fails closed | — |
| Tampered plan file | Plan is rebuilt from the log before execution | A tampered event log is not detected by a signature |
| Malformed log line | Line skipped and reported | A silently truncated event cannot be reconstructed |
| Storage exhaustion | Errors surface per file; monitor warns and continues | No quota enforcement yet |
| Sensitive logging | Logs contain paths and hashes, never content | Paths can still be sensitive; `doctor` exports paths |
| Unauthorized local access | Filesystem permissions of the home directory | No encryption at rest |

## Not implemented

- Encryption at rest.
- Signed event logs.
- Quotas and retention enforcement.
- Locking between a running monitor and a recovery run.
- Security audit. None has been performed. Do not claim one.

## Logging rules

- Never log file content.
- Never log credentials.
- Paths may be logged; treat logs as sensitive.
- Errors include the operation and the path, not the bytes.

## Reporting

Open a private security advisory on the repository. Do not include real user
files in a report; reproduce with synthetic data.
