//! Local configuration: `metadata/config.tsv`.
//!
//! Key/value records, one per line. Unknown keys are preserved so a newer
//! version can downgrade without losing settings. Invalid values fall back to
//! the default and produce a warning; a bad setting must never stop recovery.

use crate::error::Result;
use crate::meta::normalize;
use crate::model::{self, human_bytes};
use crate::store::Store;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct Config {
    /// Bytes. 0 means no limit is enforced.
    pub quota_bytes: u64,
    /// Days. 0 means keep everything.
    pub retention_days: u64,
    /// Poll interval for `monitor start`.
    pub interval_ms: u64,
    /// Default destination for recovery.
    pub default_destination: Option<PathBuf>,
    /// Language tag for a future UI.
    pub language: String,
    pub warnings: Vec<String>,
    unknown: Vec<(String, String)>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            quota_bytes: 0,
            retention_days: 0,
            interval_ms: 1000,
            default_destination: None,
            language: "en".into(),
            warnings: Vec::new(),
            unknown: Vec::new(),
        }
    }
}

impl Config {
    pub fn load(store: &Store) -> Result<Self> {
        let mut config = Config::default();
        let path = store.metadata_dir().join("config.tsv");
        if !path.is_file() {
            return Ok(config);
        }
        for line in fs::read_to_string(&path)?.lines() {
            if line.trim().is_empty() {
                continue;
            }
            let parts: Vec<&str> = line.splitn(2, '\t').collect();
            if parts.len() != 2 {
                config.warnings.push("malformed config line".into());
                continue;
            }
            let key = model::dec(parts[0]);
            let value = model::dec(parts[1]);
            match key.as_str() {
                "quota-bytes" => match value.parse() {
                    Ok(v) => config.quota_bytes = v,
                    Err(_) => config.warnings.push(format!("bad quota-bytes: {value}")),
                },
                "retention-days" => match value.parse() {
                    Ok(v) => config.retention_days = v,
                    Err(_) => config.warnings.push(format!("bad retention-days: {value}")),
                },
                "interval-ms" => match value.parse::<u64>() {
                    Ok(v) if v >= 100 => config.interval_ms = v,
                    _ => config.warnings.push(format!("bad interval-ms: {value}")),
                },
                "default-destination" if !value.is_empty() => {
                    config.default_destination = Some(PathBuf::from(value))
                }
                "language" => config.language = value,
                other => config.unknown.push((other.to_string(), value)),
            }
        }
        Ok(config)
    }

    pub fn save(&self, store: &Store) -> Result<()> {
        let mut body = String::new();
        let mut push = |k: &str, v: &str| {
            body.push_str(&model::enc(k));
            body.push('\t');
            body.push_str(&model::enc(v));
            body.push('\n');
        };
        push("quota-bytes", &self.quota_bytes.to_string());
        push("retention-days", &self.retention_days.to_string());
        push("interval-ms", &self.interval_ms.to_string());
        push(
            "default-destination",
            &self
                .default_destination
                .as_ref()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default(),
        );
        push("language", &self.language);
        for (k, v) in &self.unknown {
            push(k, v);
        }
        let tmp = store.metadata_dir().join("config.tsv.tmp");
        fs::write(&tmp, body)?;
        fs::rename(&tmp, store.metadata_dir().join("config.tsv"))?;
        Ok(())
    }

    /// Apply one setting. Returns a human description of the effect.
    pub fn set(&mut self, key: &str, value: &str) -> Result<String> {
        match key {
            "quota-bytes" => {
                let v: u64 = value
                    .parse()
                    .map_err(|_| crate::Error::Msg(format!("quota-bytes must be a number of bytes: {value}")))?;
                self.quota_bytes = v;
                Ok(if v == 0 {
                    "storage quota is now unlimited".into()
                } else {
                    format!("storage quota is now {}", human_bytes(v))
                })
            }
            "retention-days" => {
                let v: u64 = value
                    .parse()
                    .map_err(|_| crate::Error::Msg(format!("retention-days must be a number: {value}")))?;
                self.retention_days = v;
                Ok(if v == 0 {
                    "retention keeps every version".into()
                } else {
                    format!("unreferenced objects older than {v} day(s) may be removed")
                })
            }
            "interval-ms" => {
                let v: u64 = value
                    .parse()
                    .map_err(|_| crate::Error::Msg(format!("interval-ms must be a number: {value}")))?;
                if v < 100 {
                    return Err(crate::Error::Msg(
                        "interval-ms must be at least 100".into(),
                    ));
                }
                self.interval_ms = v;
                Ok(format!("poll interval is now {v} ms"))
            }
            "default-destination" => {
                let path = normalize(PathBuf::from(value).as_path())?;
                self.default_destination = Some(path.clone());
                Ok(format!("default destination is now {}", path.display()))
            }
            "language" => {
                self.language = value.to_string();
                Ok(format!("language is now {value}"))
            }
            other => Err(crate::Error::Msg(format!("unknown setting: {other}"))),
        }
    }

    /// True when the store is over its configured quota.
    pub fn over_quota(&self, used_bytes: u64) -> bool {
        self.quota_bytes > 0 && used_bytes > self.quota_bytes
    }

    pub fn describe(&self) -> Vec<(String, String)> {
        vec![
            (
                "quota-bytes".into(),
                if self.quota_bytes == 0 {
                    "unlimited".into()
                } else {
                    human_bytes(self.quota_bytes)
                },
            ),
            (
                "retention-days".into(),
                if self.retention_days == 0 {
                    "keep everything".into()
                } else {
                    format!("{} day(s)", self.retention_days)
                },
            ),
            ("interval-ms".into(), self.interval_ms.to_string()),
            (
                "default-destination".into(),
                self.default_destination
                    .as_ref()
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "not set".into()),
            ),
            ("language".into(), self.language.clone()),
        ]
    }
}
