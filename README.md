# REVERSA

**Make every digital action recoverable.**

REVERSA records what happens to your files, keeps the content of each version in a
local content-addressed store, and restores a selected past version into a new
folder without touching your current files.

Founder and Project Director: **Muhammad Husam Al-Azzam** (محمد حسام العزام)
License: **MIT**

Status: pre-release `0.1.0`. The Rust workspace compiles and the frontend passes
`tsc`. The test suite and both binaries have **not been executed**, because this
build machine blocks new binaries (`os error 4551`). The production frontend
bundle is also blocked: Rollup's native module cannot load. See
`docs/TESTING.md`.

---

## ما هو REVERSA؟ (Arabic summary)

REVERSA يسجّل التغييرات التي تحدث في الملفات على هذا الحاسوب. يحفظ نسخة من كل
إصدار داخل مخزن محلي، ويستطيع إعادة إصدار قديم إلى مجلد جديد دون لمس ملفاتك
الحالية.

- يعمل دون إنترنت، ودون حساب، ودون إرسال محتوى الملفات إلى أي خدمة.
- يخطط أولًا، ثم يعرض التعارضات، ثم ينفّذ بعد موافقتك الصريحة.
- يتحقق من كل ملف مسترجع ببصمة SHA-256 قبل أن يعلن النجاح.
- لا يدّعي أن كل عملية قابلة للعكس. يصنّف ما يراه: قابل للعكس، تعويضي، غير قابل
  للعكس، أو غير معروف.

الحالة: إصدار أولي `0.1.0`. الكود يُترجَم، لكن الاختبارات لم تُشغّل بعد على
الجهاز الذي بُني عليه. اقرأ `KNOWN_LIMITATIONS.md` قبل استخدامه على بيانات مهمة.

الترخيص: MIT. المؤسس ومدير المشروع: محمد حسام العزام.

---

## What works today

This repository contains a working Phase 1 core plus the Phase 2 recovery
foundation. Everything listed as implemented is backed by real code in
`crates/`.

| Area | Status | Notes |
| --- | --- | --- |
| File hashing (SHA-256) | Implemented | Streaming, bounded buffer |
| Content-addressed storage | Implemented | Atomic publish, verified reads, dedup |
| Filesystem observation | Implemented | Polling scan, change classification |
| Event history | Implemented | Append-only log, rebuilt index |
| Rename / move detection | Implemented | Hash-matched within one scan round |
| Recovery planning | Implemented | One resource, or a whole folder at one moment |
| Conflict detection | Implemented | Changed, deleted, missing object |
| Restore to new folder | Implemented | Verified after write |
| Batch restore (folder) | Implemented | One plan per file, executed in order |
| In-place restore | Implemented | Checkpoint first, explicit `--yes --in-place` |
| Integrity verification | Implemented | Re-hashes every object |
| Garbage collection | Implemented | Dry run by default, retention required |
| Local settings | Implemented | Quota, retention, interval, language |
| Single-writer lock | Implemented | Refuses a second writer, removes stale locks |
| CLI | Implemented | Human and `--json` output |
| Desktop interface (React) | Written, typecheck passes | Host (Tauri) not built: see `frontend/README.md` |
| Benchmark harness | Written, never run | `reversa-bench`; no number is a measurement |
| SQLite metadata | **Not implemented** | Deferred, see `docs/adr/0001-persistence.md` |
| Native OS notifications | **Not implemented** | Polling only |
| SDK (Rust / TypeScript) | **Not started** | Phase 5 |
| Encryption at rest | **Not implemented** | Planned, not designed yet |

Any feature not marked implemented is unavailable. The CLI never pretends
otherwise.

## The problem

Backups restore whole snapshots. Git covers repositories. File history is not a
causal record of what happened. Simple undo features stop at the application
that owns the file.

REVERSA takes a narrower, honest position: observe supported filesystem changes,
store every version, and rebuild a selected past state in a separate location
while preserving unrelated current files.

It does not claim that every action is reversible. A sent email cannot be
unsent. REVERSA classifies what it observes as reversible, compensatable,
irreversible, or unknown, and explains the class in the record.

## Install (development)

Requirements: Rust 1.75 or newer. No external crates are needed.

```bash
git clone <your fork url> reversa
cd reversa
cargo build --release
./target/release/reversa --help
```

On Windows the binary is `target\release\reversa.exe`.

## Use

```bash
reversa watch add ./notes
reversa monitor start            # records a baseline, then polls
reversa history
reversa inspect ./notes/todo.txt
reversa plan --resource "w1:todo.txt" --target ev-000003
reversa plan --watch w1 --target ev-000003     # plans for the whole folder
reversa recover --batch batch-xxxxxxxxxxxx --dest ./recovered --yes
reversa recover plan-xxxxxxxxxxxx --dest ./recovered --yes
reversa verify
reversa gc                                      # preview; add --yes to delete
reversa config set retention-days 30
reversa doctor --export report.txt --redact
```

State lives in `%USERPROFILE%\.reversa` (Windows) or `~/.reversa`. Override it
with `--home <dir>` or the `REVERSA_HOME` environment variable.

## How it works

```text
filesystem -> scan -> classify -> store object -> append event
                                                      |
requested version -> plan + conflicts -> approval -> restore -> verify
```

1. **Observation.** A polling scan walks the watched directories. Symlinks are
   skipped, permission errors are reported, and files are hashed with a bounded
   buffer.
2. **Storage.** Content is stored under its SHA-256 digest. Writes go to a
   temporary file, are verified, then published with a rename.
3. **Events.** Each difference becomes an event with a sequence number, hashes,
   confidence, and a reversibility class. The log is append-only.
4. **Planning.** A plan names the target version, the current state, the
   conflicts, and the bytes needed. Planning never writes to your data.
5. **Recovery.** Execution revalidates the plan, refuses stale state, restores
   into a new folder by default, and re-hashes every restored file.
6. **Verification.** `reversa verify` re-hashes every stored object.

Details: `docs/ARCHITECTURE.md`, `docs/ALGORITHM.md`,
`docs/RECOVERY_MODEL.md`.

## Safety rules

- Safe destination is the default. Original files are not touched.
- In-place recovery needs `--yes --in-place` and stores a checkpoint of the
  current bytes before writing.
- A plan is rebuilt from the event log before execution, so a hand-edited plan
  file cannot widen the operation.
- A stale plan (file changed since planning) is refused.
- A successful status is only reported after the written bytes hash to the
  expected digest.
- No file content is sent anywhere. REVERSA has no network code.

## Known limitations

Read `KNOWN_LIMITATIONS.md` before trusting REVERSA with data you cannot
recreate. The most important ones:

- Polling can miss a change that is created and reverted inside one interval.
- Resource identity is path-based, so a rename creates a new resource key.
- A plan restores one resource. Directory-level plans are not implemented.
- No encryption. The store is protected by filesystem permissions only.
- Only files are observed. Databases, registries, and cloud state are out of
  scope in this phase.

## Roadmap

Phase 0 audit: done. Phase 1 core: done. Phase 2 recovery foundation: done for a
single resource. Phases 3 to 6 (causal reconstruction, desktop app, SDK,
hardening and release) are not started. See `ROADMAP.md` and `PROGRESS.md`.

## Contributing

Read `CONTRIBUTING.md`. Data-safety changes need a test that proves the unsafe
case fails closed.

## License

MIT. See `LICENSE`.
