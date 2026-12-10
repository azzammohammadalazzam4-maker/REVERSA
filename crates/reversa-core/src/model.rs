//! Persisted domain types.
//!
//! Records are stored one per line with tab-separated, percent-encoded fields.
//! This keeps history human-auditable and avoids a parser dependency.

use crate::error::{Error, Result};
use crate::time;

/// What happened to a resource.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    Created,
    Modified,
    Deleted,
    Renamed,
    Moved,
    MetadataChanged,
    Restored,
    Verified,
}

impl EventKind {
    pub fn as_str(self) -> &'static str {
        match self {
            EventKind::Created => "created",
            EventKind::Modified => "modified",
            EventKind::Deleted => "deleted",
            EventKind::Renamed => "renamed",
            EventKind::Moved => "moved",
            EventKind::MetadataChanged => "metadata-changed",
            EventKind::Restored => "restored",
            EventKind::Verified => "verified",
        }
    }

    pub fn human(self) -> &'static str {
        match self {
            EventKind::Created => "Created",
            EventKind::Modified => "Modified",
            EventKind::Deleted => "Deleted",
            EventKind::Renamed => "Renamed",
            EventKind::Moved => "Moved",
            EventKind::MetadataChanged => "Metadata Changed",
            EventKind::Restored => "Restored",
            EventKind::Verified => "Verified",
        }
    }

    pub fn parse(s: &str) -> Result<Self> {
        match s {
            "created" => Ok(EventKind::Created),
            "modified" => Ok(EventKind::Modified),
            "deleted" => Ok(EventKind::Deleted),
            "renamed" => Ok(EventKind::Renamed),
            "moved" => Ok(EventKind::Moved),
            "metadata-changed" => Ok(EventKind::MetadataChanged),
            "restored" => Ok(EventKind::Restored),
            "verified" => Ok(EventKind::Verified),
            other => Err(Error::Msg(format!("unknown event kind: {other}"))),
        }
    }
}

/// How much we know about reversing an operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reversibility {
    Reversible,
    Compensatable,
    Irreversible,
    Unknown,
}

impl Reversibility {
    pub fn as_str(self) -> &'static str {
        match self {
            Reversibility::Reversible => "reversible",
            Reversibility::Compensatable => "compensatable",
            Reversibility::Irreversible => "irreversible",
            Reversibility::Unknown => "unknown",
        }
    }

    pub fn human(self) -> &'static str {
        match self {
            Reversibility::Reversible => "Reversible",
            Reversibility::Compensatable => "Compensatable",
            Reversibility::Irreversible => "Irreversible",
            Reversibility::Unknown => "Unknown",
        }
    }

    pub fn parse(s: &str) -> Result<Self> {
        match s {
            "reversible" => Ok(Reversibility::Reversible),
            "compensatable" => Ok(Reversibility::Compensatable),
            "irreversible" => Ok(Reversibility::Irreversible),
            "unknown" => Ok(Reversibility::Unknown),
            other => Err(Error::Msg(format!("unknown reversibility: {other}"))),
        }
    }
}

/// A recorded, ordered observation about one resource.
#[derive(Debug, Clone)]
pub struct Event {
    /// Stable event identifier, e.g. `ev-000042`.
    pub id: String,
    /// Global logical sequence number assigned by the engine.
    pub seq: u64,
    pub kind: EventKind,
    /// Resource key: `<watch-id>:<root-relative path>`.
    pub resource: String,
    /// Absolute path at the time of observation.
    pub path: String,
    pub prev_hash: Option<String>,
    pub new_hash: Option<String>,
    /// Previous absolute path for rename and move events.
    pub prev_path: Option<String>,
    pub ts_ms: u64,
    /// Who caused the change, when known.
    pub origin: String,
    /// 0-100. 100 means directly observed on the filesystem.
    pub confidence: u8,
    pub reversibility: Reversibility,
    /// Event that this event directly follows, when known.
    pub parent: Option<String>,
}

const FIELDS: usize = 13;

impl Event {
    pub fn to_line(&self) -> String {
        let parts = [
            enc(&self.id),
            self.seq.to_string(),
            enc(self.kind.as_str()),
            enc(&self.resource),
            enc(&self.path),
            enc(self.prev_hash.as_deref().unwrap_or("")),
            enc(self.new_hash.as_deref().unwrap_or("")),
            enc(self.prev_path.as_deref().unwrap_or("")),
            self.ts_ms.to_string(),
            enc(&self.origin),
            self.confidence.to_string(),
            enc(self.reversibility.as_str()),
            enc(self.parent.as_deref().unwrap_or("")),
        ];
        parts.join("\t")
    }

    pub fn from_line(line: &str) -> Result<Self> {
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() != FIELDS {
            return Err(Error::Msg(format!(
                "event record has {} fields, expected {FIELDS}",
                parts.len()
            )));
        }
        let seq = parts[1]
            .parse::<u64>()
            .map_err(|_| Error::Msg(format!("bad sequence: {}", parts[1])))?;
        let ts_ms = parts[8]
            .parse::<u64>()
            .map_err(|_| Error::Msg(format!("bad timestamp: {}", parts[8])))?;
        let confidence = parts[10]
            .parse::<u8>()
            .map_err(|_| Error::Msg(format!("bad confidence: {}", parts[10])))?;
        let opt = |s: &str| {
            let d = dec(s);
            if d.is_empty() {
                None
            } else {
                Some(d)
            }
        };
        Ok(Event {
            id: dec(parts[0]),
            seq,
            kind: EventKind::parse(&dec(parts[2]))?,
            resource: dec(parts[3]),
            path: dec(parts[4]),
            prev_hash: opt(parts[5]),
            new_hash: opt(parts[6]),
            prev_path: opt(parts[7]),
            ts_ms,
            origin: dec(parts[9]),
            confidence,
            reversibility: Reversibility::parse(&dec(parts[11]))?,
            parent: opt(parts[12]),
        })
    }

    /// True when this event left a content object that can be restored.
    pub fn has_restorable_content(&self) -> bool {
        self.new_hash.is_some() && self.kind != EventKind::Deleted
    }
}

/// One observed version of a resource.
#[derive(Debug, Clone)]
pub struct Version {
    pub hash: String,
    pub size: u64,
    pub event_id: String,
    pub ts_ms: u64,
}

impl Version {
    pub fn describe(&self) -> String {
        format!(
            "{} ({})",
            &self.hash[..12.min(self.hash.len())],
            human_bytes(self.size)
        )
    }
}

pub fn human_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/// Percent-encode the three bytes that would break a line record.
pub fn enc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '%' => out.push_str("%25"),
            '\t' => out.push_str("%09"),
            '\n' => out.push_str("%0A"),
            '\r' => out.push_str("%0D"),
            c => out.push(c),
        }
    }
    out
}

/// Reverse `enc`.
pub fn dec(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = &s[i + 1..i + 3];
            if let Ok(v) = u8::from_str_radix(hex, 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Build a new event with an id and sequence assigned by the caller.
pub fn new_event(
    seq: u64,
    kind: EventKind,
    resource: &str,
    path: &str,
    new_hash: Option<String>,
    reversibility: Reversibility,
) -> Event {
    Event {
        id: format!("ev-{seq:06}"),
        seq,
        kind,
        resource: resource.to_string(),
        path: path.to_string(),
        prev_hash: None,
        new_hash,
        prev_path: None,
        ts_ms: time::now_ms(),
        origin: "monitor".to_string(),
        confidence: 100,
        reversibility,
        parent: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_with_tabs_and_percent() {
        let mut ev = new_event(
            7,
            EventKind::Modified,
            "w1:dir/a%20b.txt",
            "C:\\tmp\\a b.txt",
            Some("a".repeat(64)),
            Reversibility::Reversible,
        );
        ev.origin = "monitor\twith tab".into();
        ev.prev_hash = Some("b".repeat(64));
        ev.prev_path = Some("C:\\old\npath".into());
        ev.parent = Some("ev-000006".into());
        let back = Event::from_line(&ev.to_line()).expect("parse");
        assert_eq!(back.id, ev.id);
        assert_eq!(back.kind, ev.kind);
        assert_eq!(back.origin, ev.origin);
        assert_eq!(back.path, ev.path);
        assert_eq!(back.prev_path, ev.prev_path);
        assert_eq!(back.reversibility, ev.reversibility);
        assert_eq!(back.seq, 7);
    }

    #[test]
    fn rejects_bad_field_count() {
        assert!(Event::from_line("ev-1\t1\tcreated").is_err());
    }

    #[test]
    fn human_sizes() {
        assert_eq!(human_bytes(512), "512 B");
        assert_eq!(human_bytes(1536), "1.5 KB");
    }
}
