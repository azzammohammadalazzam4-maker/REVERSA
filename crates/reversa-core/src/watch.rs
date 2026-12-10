//! Polling monitor: snapshot the watched roots, classify differences, store
//! content and append events.

use crate::error::Result;
use crate::meta::{Meta, NewEvent};
use crate::model::{Event, EventKind, Reversibility};
use crate::scan::{self, FileEntry, Snapshot};
use crate::store::Store;
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug, Default)]
pub struct TickResult {
    pub events: Vec<Event>,
    pub warnings: Vec<String>,
    pub scanned_files: usize,
}

impl TickResult {
    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }
}

pub struct Monitor {
    pub store: Store,
    pub meta: Meta,
    snapshots: HashMap<String, Snapshot>,
    pub warnings: Vec<String>,
}

impl Monitor {
    pub fn new(store: Store) -> Result<Self> {
        let (meta, warnings) = Meta::load(&store)?;
        Ok(Monitor {
            store,
            meta,
            snapshots: HashMap::new(),
            warnings,
        })
    }

    /// Directories never scanned: the REVERSA home itself plus the temp dir.
    fn skip_dirs(&self) -> Vec<PathBuf> {
        vec![self.store.root().to_path_buf(), std::env::temp_dir()]
    }

    /// First scan of every root. Existing files become `Created` events so the
    /// history starts from a known baseline.
    pub fn prime(&mut self) -> Result<TickResult> {
        let mut result = TickResult::default();
        let watches = self.meta.watches.clone();
        let skip = self.skip_dirs();
        for watch in &watches {
            // A root that already has history must not be re-baselined.
            let prefix = format!("{}:", watch.id);
            if self.meta.events.iter().any(|e| e.resource.starts_with(&prefix)) {
                let snap = scan::scan_root(watch, &skip, None, true);
                self.snapshots.insert(watch.id.clone(), snap);
                continue;
            }
            let snap = scan::scan_root(watch, &skip, None, true);
            result.scanned_files += snap.files.len();
            result.warnings.extend(snap.warnings.iter().cloned());
            for (rel, entry) in &snap.files {
                let key = snap.resource_key(rel);
                let Some(digest) = &entry.hash else {
                    continue;
                };
                let (stored, _) = match self.store.put_file(&entry.abs) {
                    Ok(v) => v,
                    Err(e) => {
                        result
                            .warnings
                            .push(format!("cannot store {}: {e}", entry.abs.display()));
                        continue;
                    }
                };
                let mut spec = NewEvent::new(
                    EventKind::Created,
                    &key,
                    &entry.abs.to_string_lossy(),
                );
                spec.new_hash = Some(stored);
                spec.reversibility = Reversibility::Reversible;
                spec.origin = "baseline".into();
                match self.meta.record(&self.store, spec) {
                    Ok(ev) => result.events.push(ev),
                    Err(e) => result
                        .warnings
                        .push(format!("cannot record {}: {e}", entry.abs.display())),
                }
                let _ = digest;
            }
            self.snapshots.insert(watch.id.clone(), snap);
        }
        Ok(result)
    }

    /// One observation round over every watched root.
    pub fn tick(&mut self) -> Result<TickResult> {
        if self.meta.watches.is_empty() {
            return Ok(TickResult::default());
        }
        let mut result = TickResult::default();
        let watches = self.meta.watches.clone();
        let skip = self.skip_dirs();
        for watch in &watches {
            let previous = self.snapshots.get(&watch.id).cloned();
            let snap = scan::scan_root(watch, &skip, previous.as_ref(), false);
            result.scanned_files += snap.files.len();
            result.warnings.extend(snap.warnings.iter().cloned());
            match previous {
                None => {
                    self.snapshots.insert(watch.id.clone(), snap);
                }
                Some(prev) => {
                    self.diff(&prev, &snap, &mut result)?;
                    self.snapshots.insert(watch.id.clone(), snap);
                }
            }
        }
        Ok(result)
    }

    fn diff(&mut self, prev: &Snapshot, next: &Snapshot, result: &mut TickResult) -> Result<()> {
        let mut deleted: Vec<(&String, &FileEntry)> = Vec::new();
        let mut created: Vec<(&String, &FileEntry)> = Vec::new();
        let mut modified: Vec<(&String, &FileEntry)> = Vec::new();

        for (rel, entry) in &prev.files {
            match next.files.get(rel) {
                None => deleted.push((rel, entry)),
                Some(now) => {
                    let changed = now.hash != entry.hash
                        || now.size != entry.size
                        || now.mtime_ms != entry.mtime_ms;
                    if changed {
                        modified.push((rel, now));
                    }
                }
            }
        }
        for (rel, entry) in &next.files {
            if !prev.files.contains_key(rel) {
                created.push((rel, entry));
            }
        }

        // Rename inference: matching content hash for one deletion and one
        // creation in the same round. This is inference, so confidence is below
        // 100 and the event keeps both paths.
        struct RenamePair {
            old_rel: String,
            old_abs: String,
            new_rel: String,
            new_abs: String,
        }
        let mut rename_pairs: Vec<RenamePair> = Vec::new();
        let mut used_created: Vec<usize> = Vec::new();
        let mut used_deleted: Vec<usize> = Vec::new();
        for (di, (_, old)) in deleted.iter().enumerate() {
            let Some(old_hash) = &old.hash else { continue };
            for (ci, (_, new)) in created.iter().enumerate() {
                if used_created.contains(&ci) {
                    continue;
                }
                if new.hash.as_ref() == Some(old_hash) {
                    rename_pairs.push(RenamePair {
                        old_rel: deleted[di].0.clone(),
                        old_abs: old.abs.to_string_lossy().into_owned(),
                        new_rel: created[ci].0.clone(),
                        new_abs: new.abs.to_string_lossy().into_owned(),
                    });
                    used_deleted.push(di);
                    used_created.push(ci);
                    break;
                }
            }
        }

        for pair in rename_pairs {
            let old_key = prev.resource_key(&pair.old_rel);
            let new_key = next.resource_key(&pair.new_rel);
            let kind = if dir_of(&pair.old_rel) == dir_of(&pair.new_rel) {
                EventKind::Renamed
            } else {
                EventKind::Moved
            };
            let hash = next
                .files
                .get(&pair.new_rel)
                .and_then(|e| e.hash.clone())
                .or_else(|| prev.files.get(&pair.old_rel).and_then(|e| e.hash.clone()));
            let parent = self.meta.latest(&old_key).map(|e| e.id.clone());
            let mut spec = NewEvent::new(kind, &new_key, &pair.new_abs);
            spec.prev_hash = hash.clone();
            spec.new_hash = hash.clone();
            spec.prev_path = Some(pair.old_abs);
            spec.reversibility = if hash.is_some() {
                Reversibility::Reversible
            } else {
                Reversibility::Unknown
            };
            spec.parent = parent;
            spec.confidence = 85;
            result.events.push(self.meta.record(&self.store, spec)?);
        }

        for (i, (rel, entry)) in created.iter().enumerate() {
            if used_created.contains(&i) {
                continue;
            }
            self.record_created(next, rel, entry, result)?;
        }
        for (i, (rel, entry)) in deleted.iter().enumerate() {
            if used_deleted.contains(&i) {
                continue;
            }
            let key = prev.resource_key(rel);
            let stored_hash = entry
                .hash
                .as_ref()
                .map(|h| self.store.has_object(h))
                .unwrap_or(false);
            let mut spec = NewEvent::new(
                EventKind::Deleted,
                &key,
                &entry.abs.to_string_lossy(),
            );
            spec.prev_hash = entry.hash.clone();
            spec.reversibility = if stored_hash {
                Reversibility::Reversible
            } else {
                Reversibility::Unknown
            };
            spec.parent = self.meta.latest(&key).map(|e| e.id.clone());
            spec.confidence = if stored_hash { 100 } else { 80 };
            result.events.push(self.meta.record(&self.store, spec)?);
        }
        for (rel, entry) in modified {
            let key = next.resource_key(rel);
            let Some(_old) = prev.files.get(rel) else { continue };
            match self.store.put_file(&entry.abs) {
                Ok((digest, _)) if entry.hash.as_deref().map(|h| h == digest).unwrap_or(true) => {
                    let mut spec = NewEvent::new(
                        EventKind::Modified,
                        &key,
                        &entry.abs.to_string_lossy(),
                    );
                    spec.prev_hash = prev.files.get(rel).and_then(|e| e.hash.clone());
                    spec.new_hash = Some(digest);
                    spec.reversibility = Reversibility::Reversible;
                    spec.parent = self.meta.latest(&key).map(|e| e.id.clone());
                    result.events.push(self.meta.record(&self.store, spec)?);
                }
                Ok(_) => {
                    result.warnings.push(format!(
                        "{} changed while it was being recorded; will retry next round",
                        entry.abs.display()
                    ));
                }
                Err(e) => {
                    result
                        .warnings
                        .push(format!("cannot store {}: {e}", entry.abs.display()));
                }
            }
        }
        Ok(())
    }

    fn record_created(
        &mut self,
        snap: &Snapshot,
        rel: &str,
        entry: &FileEntry,
        result: &mut TickResult,
    ) -> Result<()> {
        let key = snap.resource_key(rel);
        let (digest, _) = match self.store.put_file(&entry.abs) {
            Ok(v) => v,
            Err(e) => {
                result
                    .warnings
                    .push(format!("cannot store {}: {e}", entry.abs.display()));
                return Ok(());
            }
        };
        let mut spec = NewEvent::new(EventKind::Created, &key, &entry.abs.to_string_lossy());
        spec.new_hash = Some(digest);
        spec.reversibility = Reversibility::Reversible;
        result.events.push(self.meta.record(&self.store, spec)?);
        Ok(())
    }

    /// Poll forever. `max_ticks` and `stop` exist so tests and the CLI can bound it.
    pub fn run<F>(
        &mut self,
        interval: Duration,
        max_ticks: Option<u64>,
        mut stop: F,
    ) -> Result<()>
    where
        F: FnMut() -> bool,
    {
        let mut ticks = 0u64;
        loop {
            let tick = self.tick()?;
            for ev in &tick.events {
                println!(
                    "{} {} {}",
                    crate::time::format_iso(ev.ts_ms),
                    ev.kind.human(),
                    ev.path
                );
            }
            for warning in &tick.warnings {
                eprintln!("warning: {warning}");
            }
            ticks += 1;
            if max_ticks.map(|m| ticks >= m).unwrap_or(false) || stop() {
                break;
            }
            std::thread::sleep(interval);
        }
        Ok(())
    }
}

fn dir_of(path: &str) -> String {
    match path.rfind('/') {
        Some(i) => path[..i].to_string(),
        None => String::new(),
    }
}

/// Count how many resources a snapshot holds, for status output.
pub fn snapshot_size(files: &BTreeMap<String, FileEntry>) -> usize {
    files.len()
}
