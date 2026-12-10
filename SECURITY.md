# Security Policy

REVERSA stores copies of your files locally. Treat the REVERSA home directory as
sensitive data.

## Supported versions

Only the latest commit on the default branch receives fixes. There is no release
yet.

## Reporting a vulnerability

Report privately through the repository's security advisory feature. Include:

- Steps to reproduce with synthetic files.
- The affected command or function.
- What you expected and what happened.

Do not attach real user files, credentials, or personal paths.

## Known gaps

- No encryption at rest.
- No signed event log.
- No lock between a running monitor and a recovery run.
- No security audit has been performed.

Read `docs/SECURITY.md` for the threat model and current handling.
