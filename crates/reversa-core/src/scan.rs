//! Filesystem snapshotting.
//!
//! Phase 1 uses polling instead of OS notifications. Polling is simpler and
//! does not silently miss events when a platform watcher overflows, but it can
//! miss changes that happen and are undone inside one interval. That limit is
//! documented in `docs/ARCHITECTURE.md`.

use crate::hash;
use crate::meta::WatchedRoot;
use crate::time;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct FileEntry {
    pub abs: PathBuf,
    pub rel: String,
    pub size: u64,
    pub mtime_ms: u64,
    pub hash: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Snapshot {
    pub root_id: String,
    pub root: PathBuf,
    pub files: BTreeMap<String, FileEntry>,
    pub warnings: Vec<String>,
    pub scanned_dirs: usize,
}

impl Snapshot {
    pub fn resource_key(&self, rel: &str) -> String {
        format!("{}:{}", self.root_id, rel)
    }
}

/// Walk one watched root and hash changed files.
///
/// `previous` lets unchanged files (same size and mtime) keep their old hash.
pub fn scan_root(
    watch: &WatchedRoot,
    skip: &[PathBuf],
    previous: Option<&Snapshot>,
    hash_all: bool,
) -> Snapshot {
    let mut snapshot = Snapshot {
        root_id: watch.id.clone(),
        root: watch.path.clone(),
        files: BTreeMap::new(),
        warnings: Vec::new(),
        scanned_dirs: 0,
    };
    let mut stack = vec![watch.path.clone()];
    while let Some(dir) = stack.pop() {
        if is_skipped(&dir, skip) {
            continue;
        }
        let entries = match fs::read_dir(&dir) {
            Ok(e) => e,
            Err(e) => {
                snapshot
                    .warnings
                    .push(format!("cannot read {}: {e}", dir.display()));
                continue;
            }
        };
        snapshot.scanned_dirs += 1;
        for entry in entries {
            let entry = match entry {
                Ok(e) => e,
                Err(e) => {
                    snapshot
                        .warnings
                        .push(format!("cannot read entry in {}: {e}", dir.display()));
                    continue;
                }
            };
            let path = entry.path();
            if is_skipped(&path, skip) {
                continue;
            }
            let file_type = match entry.file_type() {
                Ok(t) => t,
                Err(e) => {
                    snapshot
                        .warnings
                        .push(format!("cannot stat {}: {e}", path.display()));
                    continue;
                }
            };
            // Never follow symlinks: a link can point outside the watch root.
            if file_type.is_symlink() {
                snapshot
                    .warnings
                    .push(format!("skipped symlink {}", path.display()));
                continue;
            }
            if file_type.is_dir() {
                stack.push(path);
                continue;
            }
            if !file_type.is_file() {
                continue;
            }
            let meta = match entry.metadata() {
                Ok(m) => m,
                Err(e) => {
                    snapshot
                        .warnings
                        .push(format!("cannot stat {}: {e}", path.display()));
                    continue;
                }
            };
            let rel = relative_key(&watch.path, &path);
            let mtime_ms = meta.modified().map(time::system_time_to_ms).unwrap_or(0);
            let size = meta.len();
            let reused = previous
                .and_then(|p| p.files.get(&rel))
                .filter(|old| !hash_all && old.size == size && old.mtime_ms == mtime_ms)
                .and_then(|old| old.hash.clone());
            let digest = match reused {
                Some(h) => Some(h),
                None => match hash::hash_file(&path) {
                    Ok(h) => Some(h),
                    Err(e) => {
                        snapshot
                            .warnings
                            .push(format!("cannot hash {}: {e}", path.display()));
                        None
                    }
                },
            };
            snapshot.files.insert(
                rel.clone(),
                FileEntry {
                    abs: path,
                    rel,
                    size,
                    mtime_ms,
                    hash: digest,
                },
            );
        }
    }
    snapshot
}

fn is_skipped(path: &Path, skip: &[PathBuf]) -> bool {
    skip.iter().any(|s| path.starts_with(s))
}

/// Root-relative key with forward slashes.
pub fn relative_key(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}
