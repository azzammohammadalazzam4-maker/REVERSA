# Next Steps

Ordered by what unblocks the most work.

1. **Get an executable environment.** Install MinGW `binutils` so `dlltool.exe`
   exists, or use the MSVC toolchain, and allow execution of built binaries.
   Without this, no test result is real.
2. **Run the suite.** `cargo test --workspace`. Start with the SHA-256 vectors.
   If they fail, stop everything else.
3. **Record the result.** Update `docs/TESTING.md` and `PROGRESS.md` with the
   output you saw.
4. **Build the Tauri host.** Implement the commands listed in
   `frontend/README.md` against `reversa-core`, then check every screen against a
   real engine on a machine where binaries run.
5. **SQLite index.** Keep the text log as the source of truth, add an index for
   history queries. This needs step 1 for `rusqlite`.
6. **Atomic batch recovery.** Decide whether a batch needs a transaction, a
   checkpoint set, or an explicit "partial success" contract, then implement the
   safest option.
7. **Persist the causal graph** and write the literature review before claiming
   anything about CSR.
8. **Benchmark for real.** Run `reversa-bench` with several file sizes and
   directory shapes, record the machine and the command line, then put numbers
   in the README.
