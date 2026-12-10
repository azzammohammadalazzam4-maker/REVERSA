//! Content-addressed object storage.
//!
//! Layout under the REVERSA home directory:
//!
//! ```text
//! <root>/objects/<aa>/<hash>   immutable content objects
//! <root>/tmp/                  in-flight writes, cleaned on open
//! <root>/metadata/             event log, watches, plans, journal
//! ```
//!
//! Objects are published with write-temp, verify, rename. A published object is
//! never modified.

use crate::error::{Error, Result};
use crate::hash;
use crate::model::human_bytes;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone)]
pub struct StorageStats {
    pub objects: usize,
    pub bytes: u64,
}

impl StorageStats {
    pub fn human(&self) -> String {
        format!("{} objects, {}", self.objects, human_bytes(self.bytes))
    }
}

/// Handle to one REVERSA home directory.
#[derive(Debug, Clone)]
pub struct Store {
    root: PathBuf,
}

impl Store {
    /// Open (and create) a REVERSA home. `tmp/` is emptied on open because any
    /// file there belongs to a write that never completed.
    pub fn open(root: impl Into<PathBuf>) -> Result<Self> {
        let store = Store { root: root.into() };
        fs::create_dir_all(store.objects_dir())?;
        fs::create_dir_all(store.tmp_dir())?;
        fs::create_dir_all(store.metadata_dir())?;
        fs::create_dir_all(store.plans_dir())?;
        store.clean_temp()?;
        Ok(store)
    }

    /// `<REVERSA_HOME>` or `%USERPROFILE%\.reversa` / `$HOME/.reversa`.
    pub fn default_root() -> PathBuf {
        if let Some(v) = std::env::var_os("REVERSA_HOME") {
            return PathBuf::from(v);
        }
        if let Some(v) = std::env::var_os("USERPROFILE") {
            return PathBuf::from(v).join(".reversa");
        }
        if let Some(v) = std::env::var_os("HOME") {
            return PathBuf::from(v).join(".reversa");
        }
        PathBuf::from(".reversa")
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn objects_dir(&self) -> PathBuf {
        self.root.join("objects")
    }

    pub fn tmp_dir(&self) -> PathBuf {
        self.root.join("tmp")
    }

    pub fn metadata_dir(&self) -> PathBuf {
        self.root.join("metadata")
    }

    pub fn plans_dir(&self) -> PathBuf {
        self.metadata_dir().join("plans")
    }

    pub fn events_path(&self) -> PathBuf {
        self.metadata_dir().join("events.tsv")
    }

    pub fn watches_path(&self) -> PathBuf {
        self.metadata_dir().join("watches.tsv")
    }

    pub fn journal_path(&self) -> PathBuf {
        self.metadata_dir().join("journal.tsv")
    }

    pub fn verifications_path(&self) -> PathBuf {
        self.metadata_dir().join("verifications.tsv")
    }

    pub fn object_path(&self, digest: &str) -> Result<PathBuf> {
        hash::check_hash(digest)?;
        Ok(self.objects_dir().join(&digest[..2]).join(digest))
    }

    pub fn has_object(&self, digest: &str) -> bool {
        match self.object_path(digest) {
            Ok(p) => p.is_file(),
            Err(_) => false,
        }
    }

    /// Stream a file into the store. Returns `(hash, size)`.
    pub fn put_file(&self, path: &Path) -> Result<(String, u64)> {
        let mut src = File::open(path)?;
        let (tmp_path, mut tmp) = self.new_temp_file()?;
        let mut hasher = hash::Sha256::new();
        let mut buf = vec![0u8; 64 * 1024];
        let mut size = 0u64;
        loop {
            let n = src.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
            tmp.write_all(&buf[..n])?;
            size += n as u64;
        }
        tmp.flush()?;
        tmp.sync_all()?;
        let digest = hash::to_hex(&hasher.finish());
        drop(tmp);
        self.publish(&tmp_path, &digest)
            .map_err(|e| Error::Msg(format!("cannot publish object {digest}: {e}")))?;
        Ok((digest, size))
    }

    /// Store an in-memory byte slice. Returns the digest.
    pub fn put_bytes(&self, data: &[u8]) -> Result<String> {
        let digest = hash::hash_bytes(data);
        if self.has_object(&digest) {
            return Ok(digest);
        }
        let (tmp_path, mut tmp) = self.new_temp_file()?;
        tmp.write_all(data)?;
        tmp.flush()?;
        tmp.sync_all()?;
        drop(tmp);
        self.publish(&tmp_path, &digest)?;
        Ok(digest)
    }

    /// Verify a temp file, then move it under its digest. Fails closed.
    fn publish(&self, tmp: &Path, digest: &str) -> Result<()> {
        let dest = self.object_path(digest)?;
        if dest.is_file() {
            // Content-addressed storage: identical bytes are already present.
            let _ = fs::remove_file(tmp);
            return Ok(());
        }
        let actual = hash::hash_file(tmp)?;
        if actual != digest {
            let _ = fs::remove_file(tmp);
            return Err(Error::Integrity(format!(
                "written object does not match its digest ({actual} != {digest})"
            )));
        }
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        match fs::rename(tmp, &dest) {
            Ok(()) => Ok(()),
            Err(_) if dest.is_file() => {
                let _ = fs::remove_file(tmp);
                Ok(())
            }
            Err(e) => {
                let _ = fs::remove_file(tmp);
                Err(Error::Io(e))
            }
        }
    }

    /// Read an object and verify its bytes before returning them.
    pub fn get_bytes(&self, digest: &str) -> Result<Vec<u8>> {
        let path = self.object_path(digest)?;
        if !path.is_file() {
            return Err(Error::NotFound(format!("object {digest}")));
        }
        let mut f = File::open(&path)?;
        let mut data = Vec::new();
        f.read_to_end(&mut data)?;
        let actual = hash::hash_bytes(&data);
        if actual != digest {
            return Err(Error::Integrity(format!(
                "object {digest} is corrupted (content hashes to {actual})"
            )));
        }
        Ok(data)
    }

    /// Copy an object to a destination file atomically and verify the result.
    pub fn copy_object_to(&self, digest: &str, dest: &Path) -> Result<u64> {
        let data = self.get_bytes(digest)?;
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = dest.with_extension(format!("reversa-{}", next_temp_id()));
        {
            let mut out = File::create(&tmp)?;
            out.write_all(&data)?;
            out.flush()?;
            out.sync_all()?;
        }
        let written = hash::hash_file(&tmp)?;
        if written != digest {
            let _ = fs::remove_file(&tmp);
            return Err(Error::Integrity(format!(
                "temporary restore file does not match {digest}"
            )));
        }
        fs::rename(&tmp, dest)?;
        if let Ok(meta) = fs::metadata(dest) {
            if meta.len() != data.len() as u64 {
                return Err(Error::Integrity(format!(
                    "size mismatch after restore of {digest}"
                )));
            }
        }
        Ok(data.len() as u64)
    }

    pub fn object_size(&self, digest: &str) -> Option<u64> {
        self.object_path(digest)
            .ok()
            .and_then(|p| fs::metadata(p).ok())
            .map(|m| m.len())
    }

    pub fn list_objects(&self) -> Result<Vec<String>> {
        let mut out = Vec::new();
        for bucket in fs::read_dir(self.objects_dir())? {
            let bucket = bucket?;
            if !bucket.file_type()?.is_dir() {
                continue;
            }
            for entry in fs::read_dir(bucket.path())? {
                let entry = entry?;
                if !entry.file_type()?.is_file() {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().into_owned();
                if hash::is_valid_hash(&name) {
                    out.push(name);
                }
            }
        }
        out.sort();
        Ok(out)
    }

    pub fn stats(&self) -> Result<StorageStats> {
        let objects = self.list_objects()?;
        let mut bytes = 0u64;
        for digest in &objects {
            bytes += self.object_size(digest).unwrap_or(0);
        }
        Ok(StorageStats {
            objects: objects.len(),
            bytes,
        })
    }

    fn new_temp_file(&self) -> Result<(PathBuf, File)> {
        let path = self.tmp_dir().join(format!("write-{}.part", next_temp_id()));
        let file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&path)
            .map_err(Error::Io)?;
        Ok((path, file))
    }

    /// Remove leftover temporary files. Called on open and after publish.
    pub fn clean_temp(&self) -> Result<usize> {
        let mut removed = 0;
        if !self.tmp_dir().is_dir() {
            return Ok(0);
        }
        for entry in fs::read_dir(self.tmp_dir())? {
            let entry = entry?;
            if entry.file_type().map(|t| t.is_file()).unwrap_or(false) {
                fs::remove_file(entry.path())?;
                removed += 1;
            }
        }
        Ok(removed)
    }
}

fn next_temp_id() -> String {
    let n = TEMP_COUNTER.fetch_add(1, Ordering::SeqCst);
    let t = crate::time::now_ms();
    let pid = std::process::id();
    format!("{t}-{pid}-{n}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_store() -> Store {
        let base = std::env::temp_dir().join(format!("reversa-store-test-{}", next_temp_id()));
        Store::open(base).expect("open store")
    }

    #[test]
    fn put_and_get_roundtrip() {
        let store = temp_store();
        let digest = store.put_bytes(b"hello reversa").expect("put");
        assert!(store.has_object(&digest));
        assert_eq!(store.get_bytes(&digest).expect("get"), b"hello reversa");
        assert_eq!(store.stats().expect("stats").objects, 1);
    }

    #[test]
    fn deduplicates_identical_content() {
        let store = temp_store();
        let a = store.put_bytes(b"same").expect("put");
        let b = store.put_bytes(b"same").expect("put");
        assert_eq!(a, b);
        assert_eq!(store.stats().expect("stats").objects, 1);
    }

    #[test]
    fn rejects_malformed_digest() {
        let store = temp_store();
        assert!(store.get_bytes("../../../etc/passwd").is_err());
        assert!(store.object_path("abc").is_err());
    }

    #[test]
    fn detects_corrupted_object() {
        let store = temp_store();
        let digest = store.put_bytes(b"original").expect("put");
        let path = store.object_path(&digest).expect("path");
        fs::write(&path, b"tampered").expect("tamper");
        assert!(store.get_bytes(&digest).is_err());
    }
}
