//! Benchmark harness.
//!
//! Every number printed here is measured on this machine in this run. Do not
//! copy a number into documentation without recording the machine and the
//! command line next to it.
//!
//! Usage: `reversa-bench [--files N] [--size BYTES] [--recover]`

use reversa_core::meta::Meta;
use reversa_core::model::EventKind;
use reversa_core::store::Store;
use reversa_core::{hash, plan, recovery, scan};
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

fn scratch(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("reversa-bench-{name}-{nanos}"));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn arg(name: &str, default: usize) -> usize {
    let raw: Vec<String> = std::env::args().collect();
    raw.iter()
        .position(|a| a == name)
        .and_then(|i| raw.get(i + 1))
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn main() {
    let files = arg("--files", 2000).max(1);
    let size = arg("--size", 4096).max(1);
    let with_recover = std::env::args().any(|a| a == "--recover");

    let base = scratch("run");
    let watched = base.join("watched");
    fs::create_dir_all(&watched).unwrap();
    let payload = vec![b'a'; size];
    let t = Instant::now();
    for i in 0..files {
        let dir = watched.join(format!("d{}", i % 20));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(format!("f{i}.dat")), &payload).unwrap();
    }
    println!("created {files} files of {size} bytes in {:.1} ms", ms(t.elapsed()));

    let store = Store::open(base.join("home")).unwrap();
    let mut meta = Meta::load(&store).unwrap().0;
    let watch = meta.add_watch(&store, &watched).unwrap();

    let t = Instant::now();
    let snapshot = scan::scan_root(&watch, &[], None, true);
    let scan_ms = ms(t.elapsed());
    println!(
        "scan: {:.1} ms for {} files ({} dirs) = {:.0} files/s",
        scan_ms,
        snapshot.files.len(),
        snapshot.scanned_dirs,
        snapshot.files.len() as f64 / (scan_ms / 1000.0).max(0.0001)
    );

    let t = Instant::now();
    let mut hashed = 0usize;
    for entry in snapshot.files.values() {
        if hash::hash_file(&entry.abs).is_ok() {
            hashed += 1;
        }
    }
    let hash_ms = ms(t.elapsed());
    println!(
        "hash: {:.1} ms for {} files = {:.1} MB/s",
        hash_ms,
        hashed,
        (hashed * size) as f64 / 1_048_576.0 / (hash_ms / 1000.0).max(0.0001)
    );

    let t = Instant::now();
    let mut stored = 0usize;
    for entry in snapshot.files.values() {
        if store.put_file(&entry.abs).is_ok() {
            stored += 1;
        }
    }
    println!(
        "ingest: {:.1} ms for {} files; store {}",
        ms(t.elapsed()),
        stored,
        store.stats().unwrap().human()
    );

    // Record one event per file, then plan from the first creation.
    let first = {
        let mut first = None;
        for rel in snapshot.files.keys().take(1) {
            let entry = &snapshot.files[rel];
            let digest = entry.hash.clone().unwrap();
            let mut spec = reversa_core::meta::NewEvent::new(
                EventKind::Created,
                &format!("{}:{}", watch.id, rel),
                &entry.abs.to_string_lossy(),
            );
            spec.new_hash = Some(digest);
            spec.reversibility = reversa_core::model::Reversibility::Reversible;
            first = Some(meta.record(&store, spec).unwrap());
        }
        first.unwrap()
    };

    let t = Instant::now();
    let built = plan::create(&store, &meta, &first.resource, &first.id).unwrap();
    println!("plan: {:.2} ms, {} operation(s)", ms(t.elapsed()), built.ops.len());

    if with_recover {
        let dest = base.join("restored");
        let t = Instant::now();
        match recovery::execute_to_destination(&store, &mut meta, &built, &dest, true) {
            Ok(report) => println!(
                "recover: {:.1} ms, status {}, verified {}",
                ms(t.elapsed()),
                report.status,
                report.verified
            ),
            Err(e) => println!("recover: failed: {e}"),
        }
    }

    let t = Instant::now();
    let report = reversa_core::integrity::verify_all(&store).unwrap();
    println!(
        "verify: {:.1} ms for {} objects ({})",
        ms(t.elapsed()),
        report.checked,
        if report.ok() { "valid" } else { "problems found" }
    );

    println!("workspace: {}", base.display());
    println!("Delete the workspace when done. No timing claim is valid without this output.");
}
