//! Checks for batches, configuration, garbage collection and the writer lock.

use reversa_core::config::Config;
use reversa_core::lock::WriterLock;
use reversa_core::meta::Meta;
use reversa_core::model::EventKind;
use reversa_core::store::Store;
use reversa_core::watch::Monitor;
use reversa_core::{gc, plan};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

fn scratch(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("reversa-batch-{name}-{nanos}"));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn setup(name: &str) -> (PathBuf, PathBuf, Monitor) {
    let base = scratch(name);
    let watched = base.join("watched");
    fs::create_dir_all(&watched).unwrap();
    fs::write(watched.join("one.txt"), b"one v1").unwrap();
    fs::write(watched.join("two.txt"), b"two v1").unwrap();
    fs::write(watched.join("notes.md"), b"notes v1").unwrap();
    let store = Store::open(base.join("home")).unwrap();
    let mut meta = Meta::load(&store).unwrap().0;
    meta.add_watch(&store, &watched).unwrap();
    let mut monitor = Monitor::new(store).unwrap();
    monitor.prime().unwrap();
    (base, watched, monitor)
}

#[test]
fn batch_covers_every_file_at_the_target_state() {
    let (_base, watched, mut monitor) = setup("folder");
    let watch_id = monitor.meta.watches[0].id.clone();
    let target = monitor
        .meta
        .events
        .iter()
        .find(|e| e.kind == EventKind::Created)
        .unwrap()
        .clone();
    let (batch, plans) =
        plan::create_batch(&monitor.store, &monitor.meta, &watch_id, &target.id).unwrap();
    assert_eq!(plans.len(), 3);
    assert_eq!(batch.plan_ids.len(), 3);
    assert!(plan::load_batch(&monitor.store, &batch.id).is_ok());
    assert!(plan::list_batches(&monitor.store)
        .unwrap()
        .contains(&batch.id));

    // A file created after the target must not appear in a batch at that target.
    std::thread::sleep(std::time::Duration::from_millis(30));
    fs::write(watched.join("later.txt"), b"later").unwrap();
    monitor.tick().unwrap();
    let (_batch2, plans2) =
        plan::create_batch(&monitor.store, &monitor.meta, &watch_id, &target.id).unwrap();
    assert_eq!(plans2.len(), 3);
    assert!(plans2.iter().all(|p| !p.resource.contains("later")));
}

#[test]
fn config_roundtrip_and_defaults() {
    let (_base, _watched, monitor) = setup("config");
    let mut config = Config::load(&monitor.store).unwrap();
    assert_eq!(config.interval_ms, 1000);
    assert_eq!(config.quota_bytes, 0);
    config.set("quota-bytes", "1048576").unwrap();
    config.set("retention-days", "7").unwrap();
    config.set("interval-ms", "500").unwrap();
    config.save(&monitor.store).unwrap();
    let loaded = Config::load(&monitor.store).unwrap();
    assert_eq!(loaded.quota_bytes, 1_048_576);
    assert_eq!(loaded.retention_days, 7);
    assert_eq!(loaded.interval_ms, 500);
    assert!(loaded.over_quota(2_000_000));
    assert!(!loaded.over_quota(1000));
}

#[test]
fn gc_deletes_nothing_by_default() {
    let (_base, _watched, monitor) = setup("gc-default");
    let mut config = Config::load(&monitor.store).unwrap();
    let report = gc::collect(&monitor.store, &monitor.meta, config.retention_days, true).unwrap();
    assert_eq!(report.deleted, 0);
    assert!(report.candidates.is_empty());
    assert!(!report.notes.is_empty());
    // Every stored object is referenced by an event.
    assert_eq!(report.unreferenced, 0);
    assert_eq!(report.referenced, report.objects);
    config.retention_days = 0;
}

#[test]
fn gc_finds_unreferenced_object_only_in_dry_run() {
    let (_base, _watched, monitor) = setup("gc-orphan");
    let orphan = monitor.store.put_bytes(b"not referenced anywhere").unwrap();
    let before = monitor.store.stats().unwrap().objects;
    let report = gc::collect(&monitor.store, &monitor.meta, 0, true).unwrap();
    assert_eq!(report.unreferenced, 1);
    assert_eq!(report.deleted, 0);
    assert!(monitor.store.has_object(&orphan));
    assert_eq!(monitor.store.stats().unwrap().objects, before);
}

#[test]
fn second_writer_is_refused() {
    let (_base, _watched, monitor) = setup("lock");
    let first = WriterLock::acquire(&monitor.store, "test").unwrap();
    assert!(WriterLock::acquire(&monitor.store, "test").is_err());
    drop(first);
    assert!(WriterLock::acquire(&monitor.store, "test").is_ok());
}
