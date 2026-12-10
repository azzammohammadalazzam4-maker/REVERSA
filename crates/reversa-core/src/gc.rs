//! Conservative garbage collection.
//!
//! An object is a candidate only when:
//! 1. no event, plan, journal line, or verification record refers to it,
//! 2. retention is enabled, and
//! 3. its modification time is older than the retention window.
//!
//! With retention disabled (the default) nothing is ever a candidate. A
//! dry run is the default in the CLI; deletion needs `--yes`.

use crate::error::Result;
use crate::hash;
use crate::meta::Meta;
use crate::model::human_bytes;
use crate::store::Store;
use crate::time;
use std::collections::BTreeSet;
use std::fs;

#[derive(Debug, Clone)]
pub struct GcReport {
    pub objects: usize,
    pub referenced: usize,
    pub unreferenced: usize,
    pub candidates: Vec<String>,
    pub candidate_bytes: u64,
    pub deleted: usize,
    pub freed_bytes: u64,
    pub dry_run: bool,
    pub retention_days: u64,
    pub notes: Vec<String>,
}

impl GcReport {
    pub fn summary(&self) -> String {
        format!(
            "{} objects, {} referenced, {} unreferenced, {} candidate(s) ({}){}",
            self.objects,
            self.referenced,
            self.unreferenced,
            self.candidates.len(),
            human_bytes(self.candidate_bytes),
            if self.dry_run { ", dry run" } else { "" }
        )
    }
}

/// Collect every digest that must be kept.
pub fn references(store: &Store, meta: &Meta) -> Result<BTreeSet<String>> {
    let mut keep = BTreeSet::new();
    for ev in &meta.events {
        if let Some(h) = &ev.prev_hash {
            if hash::is_valid_hash(h) {
                keep.insert(h.clone());
            }
        }
        if let Some(h) = &ev.new_hash {
            if hash::is_valid_hash(h) {
                keep.insert(h.clone());
            }
        }
    }
    // Plans and the journal are text records; a valid digest inside them counts
    // as a reference. This over-keeps on purpose.
    for path in [store.plans_dir(), store.metadata_dir()] {
        if !path.is_dir() {
            continue;
        }
        for entry in fs::read_dir(&path)? {
            let entry = entry?;
            if !entry.file_type()?.is_file() {
                continue;
            }
            let text = fs::read_to_string(entry.path()).unwrap_or_default();
            for token in text.split(|c: char| !c.is_ascii_hexdigit()) {
                if hash::is_valid_hash(token) {
                    keep.insert(token.to_string());
                }
            }
        }
    }
    Ok(keep)
}

pub fn collect(store: &Store, meta: &Meta, retention_days: u64, dry_run: bool) -> Result<GcReport> {
    let keep = references(store, meta)?;
    let objects = store.list_objects()?;
    let now = time::now_ms();
    let cutoff = retention_days
        .saturating_mul(24 * 60 * 60 * 1000)
        .min(now);
    let mut report = GcReport {
        objects: objects.len(),
        referenced: objects.iter().filter(|o| keep.contains(*o)).count(),
        unreferenced: objects.iter().filter(|o| !keep.contains(*o)).count(),
        candidates: Vec::new(),
        candidate_bytes: 0,
        deleted: 0,
        freed_bytes: 0,
        dry_run,
        retention_days,
        notes: Vec::new(),
    };

    if retention_days == 0 {
        report
            .notes
            .push("retention is disabled; no object is a deletion candidate".into());
        return Ok(report);
    }

    for digest in &objects {
        if keep.contains(digest) {
            continue;
        }
        let path = store.object_path(digest)?;
        let modified = fs::metadata(&path)
            .and_then(|m| m.modified())
            .map(time::system_time_to_ms)
            .unwrap_or(now);
        if modified > now.saturating_sub(cutoff) {
            continue;
        }
        report.candidates.push(digest.clone());
        report.candidate_bytes += fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    }

    if dry_run || report.candidates.is_empty() {
        return Ok(report);
    }

    // Deletion phase: recheck each object against a fresh reference set.
    let fresh_keep = references(store, meta)?;
    for digest in &report.candidates {
        if fresh_keep.contains(digest) {
            report
                .notes
                .push(format!("kept {digest}: became referenced during collection"));
            continue;
        }
        let path = store.object_path(digest)?;
        let size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        match fs::remove_file(&path) {
            Ok(()) => {
                report.deleted += 1;
                report.freed_bytes += size;
                crate::recovery::journal(
                    store,
                    &format!("gc-delete\t{digest}\t{size}\t{}", time::now_ms()),
                )?;
            }
            Err(e) => report
                .notes
                .push(format!("could not delete {digest}: {e}")),
        }
    }
    Ok(report)
}
