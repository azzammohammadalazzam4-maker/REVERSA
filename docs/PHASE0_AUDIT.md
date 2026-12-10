# Phase 0 Audit

Date: 2026-12-10
Target: `D:\REVERSA`

## 1. Repository structure discovered

The directory was empty. There was no Git repository, no source, no
documentation, and no build files.

## 2. Existing technologies

None in the target folder. Toolchain available on the machine:

| Tool | Version | Usable |
| --- | --- | --- |
| cargo | 1.100.1 | Yes, for building |
| rustc | 1.100.1, host `x86_64-pc-windows-gnu` | Yes |
| node | 24.18.1 | Yes |
| npm | 11.16.0 | Yes |
| git | present | Yes |
| dlltool | missing | No import libraries for GNU target |
| gcc / cl | missing | No C compiler |
| binary execution | blocked by Application Control | No |

## 3. Existing working features

None. Nothing could be reused.

## 4. Missing features

Everything. This phase produced the first implementation.

## 5. Technical risks

1. **Binary execution is blocked.** Build scripts, test binaries, and the
   product binary cannot run here. Any runtime claim is unverified.
2. **No C compiler and no `dlltool`.** Common crates (`rusqlite`, `windows-sys`,
   `serde` with derive) cannot be built, so the core is standard-library only.
3. **Hand-written SHA-256.** Necessary under risk 2. Test vectors exist but have
   not been executed.
4. **Polling observation** can miss short-lived changes.
5. **Path-based identity** makes rename history indirect.
6. **No locking** between monitor and recovery processes.

## 6. Recommended architecture

Layered engine crate with no dependencies, CLI on top, and a future desktop host
that calls the same library. Storage is content-addressed; the event log is the
source of truth; the index is rebuilt. Details: `docs/ARCHITECTURE.md`.

## 7. First implementation milestone

A local filesystem history engine that records create, modify, delete, rename,
and move, stores every version, lists history, plans a restore with conflicts,
restores into a new folder with verification, and verifies the store.

Delivered in this repository. See `PROGRESS.md` for what is verified and what is
not.

## 8. Commands used to validate the environment

```bash
cargo --version
rustc -vV
node --version
npm --version
where dlltool.exe
where gcc
cargo build            # a scratch crate with serde/clap/rusqlite: failed (see risks)
cargo check --workspace --all-targets
cargo test --workspace # compiled, then blocked from executing
```
