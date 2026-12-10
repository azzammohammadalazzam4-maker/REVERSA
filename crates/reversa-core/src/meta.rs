//! Append-only event log, watched-root registry, and in-memory index.
//!
//! The log is the source of truth. The index is rebuilt from it on every open,
//! so a crash can never leave the index ahead of the evidence.

use crate::error::{Error, Result};
use crate::model::{self, Event, EventKind, Reversibility, Version};
use crate::store::Store;
use crate::time;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct WatchedRoot {
    pub id: String,
    pub path: PathBuf,
    pub added_ms: u64,
}

impl WatchedRoot {
    fn to_line(&self) -> String {
        format!(
            "{}\t{}\t{}",
            model::enc(&self.id),
            model::enc(&self.path.to_string_lossy()),
            self.added_ms
        )
    }

    fn from_line(line: &str) -> Result<Self> {
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() != 3 {
            return Err(Error::Msg("malformed watch record".into()));
        }
        Ok(WatchedRoot {
            id: model::dec(parts[0]),
            path: PathBuf::from(model::dec(parts[1])),
            added_ms: parts[2].parse().unwrap_or(0),
        })
    }
}

/// Fields for one new event. Sequence, id and timestamp are assigned by `Meta`.
#[derive(Debug, Clone)]
pub struct NewEvent {
    pub kind: EventKind,
    pub resource: String,
    pub path: String,
    pub prev_hash: Option<String>,
    pub new_hash: Option<String>,
    pub prev_path: Option<String>,
    pub reversibility: Reversibility,
    pub confidence: u8,
    pub origin: String,
    pub parent: Option<String>,
}

impl NewEvent {
    pub fn new(kind: EventKind, resource: &str, path: &str) -> Self {
        NewEvent {
            kind,
            resource: resource.to_string(),
            path: path.to_string(),
            prev_hash: None,
            new_hash: None,
            prev_path: None,
            reversibility: Reversibility::Unknown,
            confidence: 100,
            origin: "monitor".to_string(),
            parent: None,
        }
    }
}

/// In-memory view of the recorded history.
pub struct Meta {
    pub events: Vec<Event>,
    pub watches: Vec<WatchedRoot>,
    next_seq: u64,
}

/// One row of the resource list.
#[derive(Debug, Clone)]
pub struct ResourceInfo {
    pub resource: String,
    pub path: String,
    pub deleted: bool,
    pub current_hash: Option<String>,
    pub last_event_id: String,
    pub last_ts_ms: u64,
    pub versions: usize,
    pub reversibility: Reversibility,
}

impl Meta {
    /// Load history. Malformed lines are skipped and reported, never guessed at.
    pub fn load(store: &Store) -> Result<(Self, Vec<String>)> {
        let mut warnings = Vec::new();
        let mut events = Vec::new();
        let path = store.events_path();
        if path.is_file() {
            let file = fs::File::open(&path)?;
            for (idx, line) in BufReader::new(file).lines().enumerate() {
                let line = line?;
                if line.trim().is_empty() {
                    continue;
                }
                match Event::from_line(&line) {
                    Ok(ev) => events.push(ev),
                    Err(e) => warnings.push(format!(
                        "{}: line {} skipped: {e}",
                        path.display(),
                        idx + 1
                    )),
                }
            }
        }
        events.sort_by_key(|e| e.seq);
        let next_seq = events.last().map(|e| e.seq + 1).unwrap_or(1);

        let mut watches = Vec::new();
        let wp = store.watches_path();
        if wp.is_file() {
            let file = fs::File::open(&wp)?;
            for (idx, line) in BufReader::new(file).lines().enumerate() {
                let line = line?;
                if line.trim().is_empty() {
                    continue;
                }
                match WatchedRoot::from_line(&line) {
                    Ok(w) => watches.push(w),
                    Err(e) => {
                        warnings.push(format!("{}: line {} skipped: {e}", wp.display(), idx + 1))
                    }
                }
            }
        }

        Ok((
            Meta {
                events,
                watches,
                next_seq,
            },
            warnings,
        ))
    }

    pub fn next_sequence(&self) -> u64 {
        self.next_seq
    }

    /// Append one event durably and return it.
    pub fn record(&mut self, store: &Store, spec: NewEvent) -> Result<Event> {
        let seq = self.next_seq;
        self.next_seq += 1;
        let ev = Event {
            id: format!("ev-{seq:06}"),
            seq,
            kind: spec.kind,
            resource: spec.resource,
            path: spec.path,
            prev_hash: spec.prev_hash,
            new_hash: spec.new_hash,
            prev_path: spec.prev_path,
            ts_ms: time::now_ms(),
            origin: spec.origin,
            confidence: spec.confidence.min(100),
            reversibility: spec.reversibility,
            parent: spec.parent,
        };
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(store.events_path())?;
        file.write_all(ev.to_line().as_bytes())?;
        file.write_all(b"\n")?;
        file.flush()?;
        file.sync_data()?;
        self.events.push(ev.clone());
        Ok(ev)
    }

    pub fn find(&self, id: &str) -> Option<&Event> {
        self.events.iter().find(|e| e.id == id)
    }

    pub fn events_for(&self, resource: &str) -> Vec<&Event> {
        self.events
            .iter()
            .filter(|e| e.resource == resource)
            .collect()
    }

    pub fn latest(&self, resource: &str) -> Option<&Event> {
        self.events.iter().rev().find(|e| e.resource == resource)
    }

    /// Distinct content versions for a resource, oldest first.
    pub fn versions_for(&self, resource: &str) -> Vec<Version> {
        let mut out: Vec<Version> = Vec::new();
        for ev in self.events.iter().filter(|e| e.resource == resource) {
            let Some(new_hash) = &ev.new_hash else { continue };
            if ev.kind == EventKind::Deleted {
                continue;
            }
            // Event records do not store size; callers that need it ask the
            // object store. Reporting 0 is honest, not a measurement.
            let size = 0;
            if out.last().map(|v| v.hash == *new_hash).unwrap_or(false) {
                continue;
            }
            out.push(Version {
                hash: new_hash.clone(),
                size,
                event_id: ev.id.clone(),
                ts_ms: ev.ts_ms,
            });
        }
        out
    }

    /// True when the last recorded event for a resource is a deletion.
    pub fn is_deleted(&self, resource: &str) -> bool {
        self.latest(resource)
            .map(|e| e.kind == EventKind::Deleted)
            .unwrap_or(false)
    }

    pub fn resources(&self) -> Vec<ResourceInfo> {
        let mut seen: Vec<String> = Vec::new();
        for ev in &self.events {
            if !seen.contains(&ev.resource) {
                seen.push(ev.resource.clone());
            }
        }
        let mut out = Vec::new();
        for resource in seen {
            if let Some(last) = self.latest(&resource) {
                out.push(ResourceInfo {
                    resource: resource.clone(),
                    path: last.path.clone(),
                    deleted: last.kind == EventKind::Deleted,
                    current_hash: last.new_hash.clone(),
                    last_event_id: last.id.clone(),
                    last_ts_ms: last.ts_ms,
                    versions: self.versions_for(&resource).len(),
                    reversibility: last.reversibility,
                });
            }
        }
        out.sort_by(|a, b| b.last_ts_ms.cmp(&a.last_ts_ms));
        out
    }

    pub fn count_of(&self, kind: EventKind) -> usize {
        self.events.iter().filter(|e| e.kind == kind).count()
    }

    // ---- watches ----

    pub fn add_watch(&mut self, store: &Store, path: &Path) -> Result<WatchedRoot> {
        let normalized = normalize(path)?;
        if !normalized.is_dir() {
            return Err(Error::NotFound(format!(
                "directory {}",
                normalized.display()
            )));
        }
        if let Some(existing) = self
            .watches
            .iter()
            .find(|w| normalize_lossy(&w.path) == normalize_lossy(&normalized))
        {
            return Err(Error::Conflict(format!(
                "{} is already watched as {}",
                normalized.display(),
                existing.id
            )));
        }
        let next = self
            .watches
            .iter()
            .filter_map(|w| w.id.strip_prefix('w'))
            .filter_map(|n| n.parse::<u64>().ok())
            .max()
            .unwrap_or(0)
            + 1;
        let watch = WatchedRoot {
            id: format!("w{next}"),
            path: normalized,
            added_ms: time::now_ms(),
        };
        self.watches.push(watch.clone());
        self.save_watches(store)?;
        Ok(watch)
    }

    pub fn remove_watch(&mut self, store: &Store, id: &str) -> Result<WatchedRoot> {
        let idx = self
            .watches
            .iter()
            .position(|w| w.id == id)
            .ok_or_else(|| Error::NotFound(format!("watch {id}")))?;
        let removed = self.watches.remove(idx);
        self.save_watches(store)?;
        Ok(removed)
    }

    pub fn save_watches(&self, store: &Store) -> Result<()> {
        let mut body = String::new();
        for w in &self.watches {
            body.push_str(&w.to_line());
            body.push('\n');
        }
        let tmp = store.metadata_dir().join("watches.tsv.tmp");
        fs::write(&tmp, body)?;
        fs::rename(&tmp, store.watches_path())?;
        Ok(())
    }
}

/// Canonical absolute path without the Windows verbatim prefix.
pub fn normalize(path: &Path) -> Result<PathBuf> {
    let mut p = fs::canonicalize(path)?;
    let s = p.to_string_lossy().into_owned();
    if let Some(rest) = s.strip_prefix("\\\\?\\") {
        p = PathBuf::from(rest);
    }
    Ok(p)
}

fn normalize_lossy(path: &Path) -> String {
    normalize(path)
        .unwrap_or_else(|_| path.to_path_buf())
        .to_string_lossy()
        .replace('\\', "/")
        .to_lowercase()
}
