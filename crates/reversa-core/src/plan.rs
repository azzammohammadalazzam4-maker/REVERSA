//! Recovery plans: analysis, conflicts, persistence and revalidation.

use crate::error::{Error, Result};
use crate::graph::Graph;
use crate::hash;
use crate::meta::Meta;
use crate::model::{self, Reversibility};
use crate::store::Store;
use crate::time;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Conflict {
    pub resource: String,
    pub kind: String,
    pub detail: String,
}

impl Conflict {
    pub fn human(&self) -> String {
        format!("{}: {} ({})", self.resource, self.kind, self.detail)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanOp {
    pub resource: String,
    pub rel: String,
    pub abs_path: PathBuf,
    pub target_hash: String,
    pub current_hash: Option<String>,
    pub current_exists: bool,
    pub bytes: u64,
    pub reversibility: Reversibility,
}

#[derive(Debug, Clone)]
pub struct Plan {
    pub id: String,
    pub created_ms: u64,
    pub resource: String,
    pub target_hash: String,
    pub target_event_id: String,
    pub target_ts_ms: u64,
    pub ops: Vec<PlanOp>,
    pub conflicts: Vec<Conflict>,
    pub missing_objects: Vec<String>,
    pub notes: Vec<String>,
}

impl Plan {
    /// `ready`, `blocked` or `needs-review`.
    pub fn status(&self) -> &'static str {
        if !self.missing_objects.is_empty() {
            "blocked"
        } else if !self.conflicts.is_empty() {
            "needs-review"
        } else {
            "ready"
        }
    }

    pub fn expected_bytes(&self) -> u64 {
        self.ops.iter().map(|o| o.bytes).sum()
    }

    pub fn restore_ops(&self) -> impl Iterator<Item = &PlanOp> {
        self.ops.iter().filter(|o| !o.target_hash.is_empty())
    }
}

/// Build a plan that restores one resource to a selected recorded version.
///
/// Multi-resource selection is deliberately not implemented yet: Phase 2 of the
/// roadmap. A plan that claims to restore more than it can is worse than a
/// narrow, correct plan.
pub fn create(store: &Store, meta: &Meta, resource: &str, target_event_id: &str) -> Result<Plan> {
    let target = meta
        .find(target_event_id)
        .ok_or_else(|| Error::NotFound(format!("event {target_event_id}")))?;
    if target.resource != resource {
        return Err(Error::Conflict(format!(
            "event {target_event_id} belongs to resource {}, not {resource}",
            target.resource
        )));
    }
    let target_hash = target
        .new_hash
        .clone()
        .ok_or_else(|| Error::Conflict(format!("event {target_event_id} has no content")))?;
    hash::check_hash(&target_hash)?;

    let rel = resource
        .split_once(':')
        .map(|(_, r)| r.to_string())
        .unwrap_or_else(|| resource.to_string());
    let abs = PathBuf::from(&target.path);
    let latest = meta.latest(resource);

    let mut plan = Plan {
        id: String::new(),
        created_ms: time::now_ms(),
        resource: resource.to_string(),
        target_hash: target_hash.clone(),
        target_event_id: target.id.clone(),
        target_ts_ms: target.ts_ms,
        ops: Vec::new(),
        conflicts: Vec::new(),
        missing_objects: Vec::new(),
        notes: Vec::new(),
    };

    if !store.has_object(&target_hash) {
        plan.missing_objects.push(target_hash.clone());
    }

    let current_exists = abs.is_file();
    let recorded_current = latest.and_then(|e| e.new_hash.clone());
    let disk_current = if current_exists {
        hash::hash_file(&abs).ok()
    } else {
        None
    };

    if !current_exists {
        plan.conflicts.push(Conflict {
            resource: resource.to_string(),
            kind: "deleted-after-target".into(),
            detail: format!("{} no longer exists on disk", abs.display()),
        });
    } else if let (Some(disk), Some(recorded)) = (&disk_current, &recorded_current) {
        if disk != recorded {
            plan.conflicts.push(Conflict {
                resource: resource.to_string(),
                kind: "changed-outside-monitor".into(),
                detail: "current file differs from the last recorded version; it changed without an event".into(),
            });
        }
    }

    if let Some(last) = latest {
        if last.seq > target.seq {
            let graph = Graph::build(&meta.events);
            let later = graph.later_changes(&meta.events, resource, target.seq);
            if !later.is_empty() {
                plan.conflicts.push(Conflict {
                    resource: resource.to_string(),
                    kind: "changed-after-target".into(),
                    detail: format!("{} later event(s) touch this resource", later.len()),
                });
            }
        }
    } else {
        plan.notes
            .push("no event history found for this resource".into());
    }

    if disk_current.as_deref() == Some(target_hash.as_str()) {
        plan.notes
            .push("current content already matches the target version".into());
    }

    let bytes = store.object_size(&target_hash).unwrap_or(0);
    plan.ops.push(PlanOp {
        resource: resource.to_string(),
        rel,
        abs_path: abs,
        target_hash: target_hash.clone(),
        current_hash: disk_current,
        current_exists,
        bytes,
        reversibility: Reversibility::Reversible,
    });

    plan.reversibility_note();
    plan.id = plan_id(&plan);
    Ok(plan)
}

impl Plan {
    fn reversibility_note(&mut self) {
        let blocked = !self.missing_objects.is_empty();
        if blocked {
            self.notes.push(
                "the historical content object is missing, so restoration cannot proceed".into(),
            );
        }
    }
}

fn plan_id(plan: &Plan) -> String {
    let seed = format!(
        "{}\u{1f}{}\u{1f}{}\u{1f}{}",
        plan.resource, plan.target_hash, plan.target_event_id, plan.created_ms
    );
    format!("plan-{}", &hash::hash_bytes(seed.as_bytes())[..12])
}

// ---- persistence ----

impl Plan {
    pub fn to_records(&self) -> String {
        let mut out = String::new();
        let kv = |k: &str, v: &str| format!("{k}\t{}\n", model::enc(v));
        out.push_str(&kv("id", &self.id));
        out.push_str(&kv("created", &self.created_ms.to_string()));
        out.push_str(&kv("resource", &self.resource));
        out.push_str(&kv("target-hash", &self.target_hash));
        out.push_str(&kv("target-event", &self.target_event_id));
        out.push_str(&kv("target-ts", &self.target_ts_ms.to_string()));
        for note in &self.notes {
            out.push_str(&kv("note", note));
        }
        for c in &self.conflicts {
            out.push_str(&format!(
                "conflict\t{}\t{}\t{}\n",
                model::enc(&c.resource),
                model::enc(&c.kind),
                model::enc(&c.detail)
            ));
        }
        for m in &self.missing_objects {
            out.push_str(&format!("missing\t{}\n", model::enc(m)));
        }
        for op in &self.ops {
            out.push_str(&format!(
                "op\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                model::enc(&op.resource),
                model::enc(&op.rel),
                model::enc(&op.abs_path.to_string_lossy()),
                model::enc(&op.target_hash),
                model::enc(op.current_hash.as_deref().unwrap_or("")),
                if op.current_exists { "1" } else { "0" },
                op.bytes,
                model::enc(op.reversibility.as_str()),
            ));
        }
        out
    }

    pub fn from_records(text: &str) -> Result<Plan> {
        let mut plan = Plan {
            id: String::new(),
            created_ms: 0,
            resource: String::new(),
            target_hash: String::new(),
            target_event_id: String::new(),
            target_ts_ms: 0,
            ops: Vec::new(),
            conflicts: Vec::new(),
            missing_objects: Vec::new(),
            notes: Vec::new(),
        };
        for line in text.lines() {
            if line.trim().is_empty() {
                continue;
            }
            let parts: Vec<&str> = line.split('\t').collect();
            match parts[0] {
                "id" if parts.len() == 2 => plan.id = model::dec(parts[1]),
                "created" if parts.len() == 2 => {
                    plan.created_ms = parts[1].parse().unwrap_or(0);
                }
                "resource" if parts.len() == 2 => plan.resource = model::dec(parts[1]),
                "target-hash" if parts.len() == 2 => plan.target_hash = model::dec(parts[1]),
                "target-event" if parts.len() == 2 => plan.target_event_id = model::dec(parts[1]),
                "target-ts" if parts.len() == 2 => {
                    plan.target_ts_ms = parts[1].parse().unwrap_or(0);
                }
                "note" if parts.len() == 2 => plan.notes.push(model::dec(parts[1])),
                "missing" if parts.len() == 2 => plan.missing_objects.push(model::dec(parts[1])),
                "conflict" if parts.len() == 4 => plan.conflicts.push(Conflict {
                    resource: model::dec(parts[1]),
                    kind: model::dec(parts[2]),
                    detail: model::dec(parts[3]),
                }),
                "op" if parts.len() == 9 => {
                    let target_hash = model::dec(parts[4]);
                    if !hash::is_valid_hash(&target_hash) {
                        return Err(Error::Integrity(format!(
                            "plan {} has a malformed target hash",
                            plan.id
                        )));
                    }
                    let current = model::dec(parts[5]);
                    plan.ops.push(PlanOp {
                        resource: model::dec(parts[1]),
                        rel: model::dec(parts[2]),
                        abs_path: PathBuf::from(model::dec(parts[3])),
                        current_hash: if current.is_empty() { None } else { Some(current) },
                        current_exists: parts[6] == "1",
                        bytes: parts[7].parse().unwrap_or(0),
                        target_hash,
                        reversibility: Reversibility::parse(&model::dec(parts[8]))?,
                    });
                }
                _ => return Err(Error::Msg(format!("malformed plan record: {line}"))),
            }
        }
        if plan.id.is_empty() || plan.ops.is_empty() {
            return Err(Error::Msg("plan record is incomplete".into()));
        }
        Ok(plan)
    }
}

pub fn save(store: &Store, plan: &Plan) -> Result<PathBuf> {
    let path = store.plans_dir().join(format!("{}.plan", plan.id));
    let tmp = store.plans_dir().join(format!("{}.tmp", plan.id));
    fs::write(&tmp, plan.to_records())?;
    fs::rename(&tmp, &path)?;
    Ok(path)
}

pub fn load(store: &Store, plan_id: &str) -> Result<Plan> {
    if !plan_id.starts_with("plan-")
        || !plan_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        return Err(Error::Msg(format!("invalid plan id: {plan_id}")));
    }
    let path = store.plans_dir().join(format!("{plan_id}.plan"));
    if !path.is_file() {
        return Err(Error::NotFound(format!("plan {plan_id}")));
    }
    Plan::from_records(&fs::read_to_string(path)?)
}

pub fn list(store: &Store) -> Result<Vec<String>> {
    let mut out = Vec::new();
    for entry in fs::read_dir(store.plans_dir())? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if let Some(id) = name.strip_suffix(".plan") {
            if time_is_plausible(id) {
                out.push(id.to_string());
            }
        }
    }
    out.sort();
    Ok(out)
}

fn time_is_plausible(id: &str) -> bool {
    id.starts_with("plan-") && !id.contains("..")
}

// ---- multi-resource batches ----

/// A set of per-resource plans captured at one point in a watch root.
#[derive(Debug, Clone)]
pub struct Batch {
    pub id: String,
    pub watch_id: String,
    pub target_event: String,
    pub target_seq: u64,
    pub created_ms: u64,
    pub plan_ids: Vec<String>,
}

impl Batch {
    pub fn to_records(&self) -> String {
        let mut out = String::new();
        let kv = |k: &str, v: &str| format!("{k}\t{}\n", model::enc(v));
        out.push_str(&kv("id", &self.id));
        out.push_str(&kv("watch", &self.watch_id));
        out.push_str(&kv("target-event", &self.target_event));
        out.push_str(&kv("target-seq", &self.target_seq.to_string()));
        out.push_str(&kv("created", &self.created_ms.to_string()));
        for id in &self.plan_ids {
            out.push_str(&format!("plan\t{}\n", model::enc(id)));
        }
        out
    }

    pub fn from_records(text: &str) -> Result<Batch> {
        let mut batch = Batch {
            id: String::new(),
            watch_id: String::new(),
            target_event: String::new(),
            target_seq: 0,
            created_ms: 0,
            plan_ids: Vec::new(),
        };
        for line in text.lines() {
            if line.trim().is_empty() {
                continue;
            }
            let parts: Vec<&str> = line.split('\t').collect();
            match parts[0] {
                "id" if parts.len() == 2 => batch.id = model::dec(parts[1]),
                "watch" if parts.len() == 2 => batch.watch_id = model::dec(parts[1]),
                "target-event" if parts.len() == 2 => batch.target_event = model::dec(parts[1]),
                "target-seq" if parts.len() == 2 => {
                    batch.target_seq = parts[1].parse().unwrap_or(0)
                }
                "created" if parts.len() == 2 => {
                    batch.created_ms = parts[1].parse().unwrap_or(0)
                }
                "plan" if parts.len() == 2 => batch.plan_ids.push(model::dec(parts[1])),
                _ => return Err(Error::Msg("malformed batch record".into())),
            }
        }
        if batch.id.is_empty() {
            return Err(Error::Msg("batch record is incomplete".into()));
        }
        Ok(batch)
    }
}

fn batches_dir(store: &Store) -> PathBuf {
    store.metadata_dir().join("batches")
}

/// Build one plan per resource in `watch_id` as it stood at `target_event_id`.
/// Resources created after the target are excluded, and so are deletions.
pub fn create_batch(
    store: &Store,
    meta: &Meta,
    watch_id: &str,
    target_event_id: &str,
) -> Result<(Batch, Vec<Plan>)> {
    let target = meta
        .find(target_event_id)
        .ok_or_else(|| Error::NotFound(format!("event {target_event_id}")))?;
    if !target.resource.starts_with(&format!("{watch_id}:")) {
        return Err(Error::Conflict(format!(
            "event {target_event_id} does not belong to watch {watch_id}"
        )));
    }
    let prefix = format!("{watch_id}:");
    let mut resources: Vec<String> = Vec::new();
    for ev in &meta.events {
        if ev.resource.starts_with(&prefix) && !resources.contains(&ev.resource) {
            resources.push(ev.resource.clone());
        }
    }
    resources.sort();

    let mut plans = Vec::new();
    let mut notes = Vec::new();
    for resource in resources {
        let at_target = meta
            .events
            .iter()
            .filter(|e| e.resource == resource && e.seq <= target.seq)
            .last();
        let Some(ev) = at_target else { continue };
        if ev.kind == crate::model::EventKind::Deleted || ev.new_hash.is_none() {
            notes.push(format!("{resource}: did not exist at the target state"));
            continue;
        }
        match create(store, meta, &resource, &ev.id) {
            Ok(plan) => plans.push(plan),
            Err(e) => notes.push(format!("{resource}: skipped ({e})")),
        }
    }
    if plans.is_empty() {
        return Err(Error::Conflict(
            "no restorable resource exists at the selected state".into(),
        ));
    }
    let sep = '\u{1f}';
    let seed = format!("{watch_id}{sep}{}{sep}{}", target.seq, time::now_ms());
    let id = format!("batch-{}", &hash::hash_bytes(seed.as_bytes())[..12]);
    let batch = Batch {
        id,
        watch_id: watch_id.to_string(),
        target_event: target.id.clone(),
        target_seq: target.seq,
        created_ms: time::now_ms(),
        plan_ids: plans.iter().map(|p| p.id.clone()).collect(),
    };
    for plan in &plans {
        save(store, plan)?;
    }
    save_batch(store, &batch)?;
    for note in notes {
        eprintln!("note: {note}");
    }
    Ok((batch, plans))
}

pub fn save_batch(store: &Store, batch: &Batch) -> Result<PathBuf> {
    fs::create_dir_all(batches_dir(store))?;
    let path = batches_dir(store).join(format!("{}.batch", batch.id));
    let tmp = batches_dir(store).join(format!("{}.tmp", batch.id));
    fs::write(&tmp, batch.to_records())?;
    fs::rename(&tmp, &path)?;
    Ok(path)
}

pub fn load_batch(store: &Store, batch_id: &str) -> Result<Batch> {
    if !batch_id.starts_with("batch-")
        || !batch_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        return Err(Error::Msg(format!("invalid batch id: {batch_id}")));
    }
    let path = batches_dir(store).join(format!("{batch_id}.batch"));
    if !path.is_file() {
        return Err(Error::NotFound(format!("batch {batch_id}")));
    }
    Batch::from_records(&fs::read_to_string(path)?)
}

pub fn list_batches(store: &Store) -> Result<Vec<String>> {
    let dir = batches_dir(store);
    let mut out = Vec::new();
    if !dir.is_dir() {
        return Ok(out);
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if let Some(id) = name.strip_suffix(".batch") {
            out.push(id.to_string());
        }
    }
    out.sort();
    Ok(out)
}

/// Recheck a persisted plan against the current disk state.
/// Returns the list of reasons the plan is stale; empty means it is safe to run.
pub fn revalidate(store: &Store, plan: &Plan) -> Vec<String> {
    let mut reasons = Vec::new();
    for op in &plan.ops {
        if !store.has_object(&op.target_hash) {
            reasons.push(format!(
                "{}: historical object is missing",
                op.resource
            ));
        }
        if op.current_exists {
            match hash::hash_file(&op.abs_path) {
                Ok(current) => {
                    if Some(&current) != op.current_hash.as_ref() {
                        reasons.push(format!("{}: current file changed since planning", op.resource));
                    }
                }
                Err(e) => reasons.push(format!("{}: cannot read current file ({e})", op.resource)),
            }
        } else if op.abs_path.is_file() {
            reasons.push(format!("{}: file appeared since planning", op.resource));
        }
    }
    reasons
}

/// True when `candidate` is inside `root`.
pub fn is_inside(candidate: &Path, root: &Path) -> bool {
    match (fs::canonicalize(candidate), fs::canonicalize(root)) {
        (Ok(c), Ok(r)) => c.starts_with(r),
        _ => false,
    }
}
