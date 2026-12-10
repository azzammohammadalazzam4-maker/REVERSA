# Building

```bash
cargo build                 # debug
cargo build --release       # release
```

Workspace members:

- `crates/reversa-core` - engine library.
- `crates/reversa-cli` - the `reversa` binary.

## Toolchain notes

This repository currently builds with the standard library only. That decision
is explained in `docs/adr/0001-persistence.md`. Do not add a crate with a build
script, procedural macro, or native dependency without first confirming that the
build environment can execute build scripts.

## Environment used for the recorded build

- Windows, `x86_64-pc-windows-gnu`, `cargo 1.100.1`, `rustc 1.100.1`.
- `dlltool.exe` is absent on this machine, so crates that link `windows-sys`
  fail. This is why the core has no dependencies.

## Executable policy

The recorded environment blocks execution of newly built binaries with
`os error 4551` (Application Control). Compilation succeeds; running the binary
and running tests do not. See `TESTING.md`.
