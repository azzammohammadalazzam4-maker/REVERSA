//! End-to-end checks for the Phase 1/2 engine.
//!
//! These tests create real directories under the system temp folder.

use reversa_core::meta::Meta;
use reversa_core::model::EventKind;
use reversa_core::store::Store;
use reversa_core::watch::Monitor;
use reversa_core::{plan, recovery};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

fn scratch(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("reversa-test-{name}-{nanos}"));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn setup(name: &str) -> (PathBuf, PathBuf, Monitor) {
    let base = scratch(name);
    let watched = base.join("watched");
    fs::create_dir_all(&watched).unwrap();
    fs::write(watched.join("app.txt"), b"version one").unwrap();
    fs::write(watched.join("unrelated.txt"), b"keep me").unwrap();
    let store = Store::open(base.join("home")).unwrap();
    let mut meta = Meta::load(&store).unwrap().0;
    meta.add_watch(&store, &watched).unwrap();
    let mut monitor = Monitor::new(store).unwrap();
    let primed = monitor.prime().unwrap();
    assert_eq!(primed.events.len(), 2, "baseline must record both files");
    (base, watched, monitor)
}

fn event_for<'a>(
    meta: &'a Meta,
    path: &Path,
    kind: EventKind,
) -> &'a reversa_core::Event {
    meta.events
        .iter()
        .find(|e| Path::new(&e.path) == path && e.kind == kind)
        .expect("event exists")
}

#[test]
fn modify_is_recorded_and_recoverable() {
    let (_base, watched, mut monitor) = setup("modify");
    let target = watched.join("app.txt");

    std::thread::sleep(std::time::Duration::from_millis(30));
    fs::write(&target, b"version two").unwrap();
    let tick = monitor.tick().unwrap();
    assert_eq!(tick.events.len(), 1);
    assert_eq!(tick.events[0].kind, EventKind::Modified);
    assert_eq!(tick.events[0].prev_hash.is_some(), true);

    let created = event_for(&monitor.meta, &target, EventKind::Created).clone();
    let key = created.resource.clone();

    let built = plan::create(&monitor.store, &monitor.meta, &key, &created.id).unwrap();
    assert_eq!(built.ops.len(), 1);
    assert_eq!(built.status(), "needs-review", "a later change is a conflict");
    assert!(built
        .conflicts
        .iter()
        .any(|c| c.kind == "changed-after-target"));

    let saved = plan::save(&monitor.store, &built).unwrap();
    assert!(saved.is_file());
    let loaded = plan::load(&monitor.store, &built.id).unwrap();
    assert_eq!(loaded.target_hash, built.target_hash);

    let dest = scratch("modify-out");
    let mut meta = Meta::load(&monitor.store).unwrap().0;
    let report = recovery::execute_to_destination(
        &monitor.store,
        &mut meta,
        &loaded,
        &dest,
        true,
    )
    .unwrap();
    assert_eq!(report.status, "completed");
    assert_eq!(report.restored, 1);
    assert_eq!(report.verified, 1);
    assert_eq!(fs::read(dest.join("app.txt")).unwrap(), b"version one");
    // Unrelated files are not copied into the recovery destination.
    assert!(!dest.join("unrelated.txt").exists());
    // The original file is untouched in safe-destination mode.
    assert_eq!(fs::read(&target).unwrap(), b"version two");
}

#[test]
fn recovery_requires_approval() {
    let (_base, watched, mut monitor) = setup("approval");
    let target = watched.join("app.txt");
    std::thread::sleep(std::time::Duration::from_millis(30));
    fs::write(&target, b"changed").unwrap();
    monitor.tick().unwrap();
    let created = event_for(&monitor.meta, &target, EventKind::Created).clone();
    let built = plan::create(&monitor.store, &monitor.meta, &created.resource, &created.id).unwrap();
    let dest = scratch("approval-out");
    let mut meta = Meta::load(&monitor.store).unwrap().0;
    let result = recovery::execute_to_destination(&monitor.store, &mut meta, &built, &dest, false);
    assert!(result.is_err());
    assert!(!dest.join("app.txt").exists());
}

#[test]
fn delete_and_rename_are_classified() {
    let (_base, watched, mut monitor) = setup("rename");
    let a = watched.join("app.txt");
    std::thread::sleep(std::time::Duration::from_millis(30));
    fs::rename(&a, watched.join("app-renamed.txt")).unwrap();
    let tick = monitor.tick().unwrap();
    assert_eq!(tick.events.len(), 1);
    assert_eq!(tick.events[0].kind, EventKind::Renamed);
    assert_eq!(tick.events[0].confidence, 85);
    assert!(tick.events[0].prev_path.is_some());

    std::thread::sleep(std::time::Duration::from_millis(30));
    fs::remove_file(watched.join("app-renamed.txt")).unwrap();
    let tick = monitor.tick().unwrap();
    assert_eq!(tick.events.len(), 1);
    assert_eq!(tick.events[0].kind, EventKind::Deleted);
}

#[test]
fn stored_objects_verify_and_detect_tampering() {
    let (_base, _watched, monitor) = setup("integrity");
    let report = reversa_core::integrity::verify_all(&monitor.store).unwrap();
    assert!(report.ok(), "{}", report.summary());
    assert_eq!(report.checked, report.valid);

    let hash = monitor
        .store
        .put_bytes(b"tamper target")
        .expect("store object");
    let path = monitor.store.object_path(&hash).unwrap();
    fs::write(&path, b"tampered").unwrap();
    let after = reversa_core::integrity::verify_all(&monitor.store).unwrap();
    assert!(!after.ok());
    assert!(after.corrupted.contains(&hash));
}

#[test]
fn event_log_survives_reload() {
    let (_base, watched, mut monitor) = setup("reload");
    std::thread::sleep(std::time::Duration::from_millis(30));
    fs::write(watched.join("app.txt"), b"reloaded").unwrap();
    monitor.tick().unwrap();
    let count = monitor.meta.events.len();
    let reloaded = Meta::load(&monitor.store).unwrap().0;
    assert_eq!(reloaded.events.len(), count);
    assert_eq!(reloaded.next_sequence(), count as u64 + 1);
}
