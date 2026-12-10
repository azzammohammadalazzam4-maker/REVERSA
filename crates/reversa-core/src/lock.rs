//! Single-writer lock for a REVERSA home.
//!
//! Two processes writing the same home could interleave sequence numbers and
//! object publication. The lock is a file created with `create_new`, which is
//! atomic on the supported platforms. It records the process id and the start
//! time, and is removed on drop.
//!
//! Limits, stated plainly:
//! * A crash leaves the file behind.
//! * Stale detection uses file age (default 30 minutes), not liveness.
//! * This is mutual exclusion between cooperating processes, not a security
//!   boundary.

use crate::error::{Error, Result};
use crate::store::Store;
use crate::time;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;

const STALE_AFTER_MS: u64 = 30 * 60 * 1000;

pub struct WriterLock {
    path: PathBuf,
    released: bool,
}

impl WriterLock {
    /// Take the lock. Fails when another live process holds it.
    pub fn acquire(store: &Store, purpose: &str) -> Result<Self> {
        let path = store.metadata_dir().join("writer.lock");
        match OpenOptions::new().create_new(true).write(true).open(&path) {
            Ok(mut file) => {
                let body = format!(
                    "pid={}\nstarted={}\npurpose={}\n",
                    std::process::id(),
                    time::now_ms(),
                    purpose
                );
                file.write_all(body.as_bytes())?;
                file.flush()?;
                Ok(WriterLock {
                    path,
                    released: false,
                })
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                let existing = fs::read_to_string(&path).unwrap_or_default();
                let age = fs::metadata(&path)
                    .and_then(|m| m.modified())
                    .map(time::system_time_to_ms)
                    .map(|t| time::now_ms().saturating_sub(t))
                    .unwrap_or(0);
                let holder = existing
                    .lines()
                    .find(|l| l.starts_with("purpose="))
                    .map(|l| l.trim_start_matches("purpose=").to_string())
                    .unwrap_or_else(|| "unknown".into());
                if age > STALE_AFTER_MS {
                    // A stale lock is replaced, but only after saying so.
                    fs::remove_file(&path)?;
                    eprintln!(
                        "warning: removed stale lock ({holder}) left {age} ms ago"
                    );
                    return WriterLock::acquire(store, purpose);
                }
                Err(Error::Conflict(format!(
                    "another REVERSA process is active in this home ({holder}). \
                     Finish it, or delete {} if you are sure it is gone.",
                    path.display()
                )))
            }
            Err(e) => Err(Error::Io(e)),
        }
    }

    pub fn release(&mut self) {
        if !self.released {
            let _ = fs::remove_file(&self.path);
            self.released = true;
        }
    }
}

impl Drop for WriterLock {
    fn drop(&mut self) {
        self.release();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_acquire_is_refused() {
        let base = std::env::temp_dir().join(format!(
            "reversa-lock-{}",
            time::now_ms()
        ));
        let store = Store::open(&base).unwrap();
        let first = WriterLock::acquire(&store, "test").unwrap();
        assert!(WriterLock::acquire(&store, "test").is_err());
        drop(first);
        assert!(WriterLock::acquire(&store, "test").is_ok());
        let _ = fs::remove_dir_all(base);
    }
}
