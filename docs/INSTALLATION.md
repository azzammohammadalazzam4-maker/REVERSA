# Installation

## Requirements

- Rust 1.75 or newer, stable.
- A working linker for your platform.
- No external crates, so no network access is needed to build.

## Build from source

```bash
cd reversa
cargo build --release
```

Binary:

- Windows: `target\release\reversa.exe`
- Linux / macOS: `target/release/reversa`

Add the binary to `PATH` or call it with its full path.

## First run

```bash
reversa status
reversa watch add "C:\Users\me\Documents\notes"
reversa monitor start
```

`monitor start` records a baseline of the current files, then polls for changes.
Leave it running, or run it again later; history is persistent.

Stop a running monitor from another terminal:

```bash
reversa monitor stop
```

## Storage location

Default: `%USERPROFILE%\.reversa` or `~/.reversa`.

Change it per command with `--home <dir>`, or set `REVERSA_HOME`.

## Uninstall

1. Stop the monitor.
2. Delete the binary.
3. Delete the REVERSA home directory to remove all recorded history.

Deleting the home directory deletes every stored version. There is no undo for
that, and REVERSA cannot restore from a deleted store.
