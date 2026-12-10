//! Integrity verification of stored content objects.

use crate::error::Result;
use crate::hash;
use crate::store::Store;
use crate::time;
use std::fs::{self, OpenOptions};
use std::io::Write;

#[derive(Debug, Clone)]
pub struct IntegrityReport {
    pub checked: usize,
    pub valid: usize,
    pub missing: Vec<String>,
    pub corrupted: Vec<String>,
    pub bytes: u64,
    pub started_ms: u64,
    pub finished_ms: u64,
}

impl IntegrityReport {
    pub fn ok(&self) -> bool {
        self.missing.is_empty() && self.corrupted.is_empty()
    }

    pub fn summary(&self) -> String {
        format!(
            "{} objects checked: {} valid, {} missing, {} corrupted",
            self.checked,
            self.valid,
            self.missing.len(),
            self.corrupted.len()
        )
    }
}

/// Re-hash every stored object and compare it with its name.
pub fn verify_all(store: &Store) -> Result<IntegrityReport> {
    let start = time::now_ms();
    let objects = store.list_objects()?;
    let mut report = IntegrityReport {
        checked: objects.len(),
        valid: 0,
        missing: Vec::new(),
        corrupted: Vec::new(),
        bytes: 0,
        started_ms: start,
        finished_ms: 0,
    };
    for digest in &objects {
        let path = store.object_path(digest)?;
        if !path.is_file() {
            report.missing.push(digest.clone());
            continue;
        }
        match hash::hash_file(&path) {
            Ok(actual) if actual == *digest => {
                report.valid += 1;
                report.bytes += fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            }
            _ => report.corrupted.push(digest.clone()),
        }
    }
    report.finished_ms = time::now_ms();
    Ok(report)
}

/// Append one verification record to `metadata/verifications.tsv`.
pub fn record(store: &Store, report: &IntegrityReport) -> Result<()> {
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(store.verifications_path())?;
    writeln!(
        file,
        "{}\t{}\t{}\t{}\t{}\t{}",
        report.started_ms,
        report.checked,
        report.valid,
        report.missing.len(),
        report.corrupted.len(),
        report.finished_ms
    )?;
    file.flush()?;
    Ok(())
}
