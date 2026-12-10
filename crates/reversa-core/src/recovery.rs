//! Execution of approved recovery plans, with journaling and verification.

use crate::error::{Error, Result};
use crate::meta::{Meta, NewEvent};
use crate::model::{EventKind, Reversibility};
use crate::plan::{self, Plan};
use crate::store::Store;
use crate::time;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct StepOutcome {
    pub resource: String,
    pub destination: PathBuf,
    pub ok: bool,
    pub message: String,
    pub bytes: u64,
}

#[derive(Debug, Clone)]
pub struct RecoveryReport {
    pub plan_id: String,
    pub destination: PathBuf,
    pub status: String,
    pub steps: Vec<StepOutcome>,
    pub warnings: Vec<String>,
    pub restored: usize,
    pub failed: usize,
    pub verified: usize,
    pub started_ms: u64,
    pub finished_ms: u64,
}

impl RecoveryReport {
    fn new(plan: &Plan, destination: &Path) -> Self {
        RecoveryReport {
            plan_id: plan.id.clone(),
            destination: destination.to_path_buf(),
            status: "running".into(),
            steps: Vec::new(),
            warnings: Vec::new(),
            restored: 0,
            failed: 0,
            verified: 0,
            started_ms: time::now_ms(),
            finished_ms: 0,
        }
    }

    pub fn human_status(&self) -> &'static str {
        match self.status.as_str() {
            "completed" => "Completed",
            "completed-with-warnings" => "Completed with warnings",
            "failed" => "Failed",
            "blocked" => "Blocked",
            _ => "Unknown",
        }
    }
}

/// Execute a plan into a separate destination directory.
///
/// Original files are never touched. `approve` must be true; the CLI maps it to
/// an explicit `--yes` flag.
pub fn execute_to_destination(
    store: &Store,
    meta: &mut Meta,
    plan: &Plan,
    destination: &Path,
    approve: bool,
) -> Result<RecoveryReport> {
    if !approve {
        return Err(Error::Conflict(
            "recovery needs explicit approval (pass --yes after reviewing the plan)".into(),
        ));
    }
    if !plan.missing_objects.is_empty() {
        return Err(Error::Conflict(format!(
            "plan {} is blocked: {} historical object(s) are missing",
            plan.id,
            plan.missing_objects.len()
        )));
    }
    let stale = plan::revalidate(store, plan);
    if !stale.is_empty() {
        return Err(Error::Conflict(format!(
            "plan {} is stale: {}",
            plan.id,
            stale.join("; ")
        )));
    }

    fs::create_dir_all(destination)?;
    let dest_root = fs::canonicalize(destination)?;
    for op in &plan.ops {
        if plan::is_inside(&op.abs_path, &dest_root) || op.abs_path == dest_root {
            return Err(Error::Conflict(format!(
                "destination {} contains the resource being restored",
                dest_root.display()
            )));
        }
    }

    let mut report = RecoveryReport::new(plan, &dest_root);
    journal(
        store,
        &format!(
            "recovery-start\t{}\t{}\t{}",
            plan.id,
            crate::model::enc(&dest_root.to_string_lossy()),
            report.started_ms
        ),
    )?;

    for op in &plan.ops {
        let dest_path = safe_join(&dest_root, &op.rel)?;
        match store.copy_object_to(&op.target_hash, &dest_path) {
            Ok(bytes) => {
                let written = crate::hash::hash_file(&dest_path)?;
                if written != op.target_hash {
                    report.failed += 1;
                    report.steps.push(StepOutcome {
                        resource: op.resource.clone(),
                        destination: dest_path.clone(),
                        ok: false,
                        message: "written file failed hash verification".into(),
                        bytes,
                    });
                    report.status = "failed".into();
                    break;
                }
                report.restored += 1;
                report.verified += 1;
                report.steps.push(StepOutcome {
                    resource: op.resource.clone(),
                    destination: dest_path.clone(),
                    ok: true,
                    message: "restored and verified".into(),
                    bytes,
                });
                journal(
                    store,
                    &format!(
                        "restored\t{}\t{}\t{}\t{}",
                        plan.id,
                        crate::model::enc(&op.resource),
                        crate::model::enc(&dest_path.to_string_lossy()),
                        op.target_hash
                    ),
                )?;
                let mut spec = NewEvent::new(
                    EventKind::Restored,
                    &op.resource,
                    &dest_path.to_string_lossy(),
                );
                spec.new_hash = Some(op.target_hash.clone());
                spec.reversibility = Reversibility::Reversible;
                spec.origin = "recovery".into();
                spec.parent = Some(plan.target_event_id.clone());
                if let Err(e) = meta.record(store, spec) {
                    report
                        .warnings
                        .push(format!("restore succeeded but event was not recorded: {e}"));
                }
            }
            Err(e) => {
                report.failed += 1;
                report.status = "failed".into();
                report.steps.push(StepOutcome {
                    resource: op.resource.clone(),
                    destination: dest_path,
                    ok: false,
                    message: e.to_string(),
                    bytes: 0,
                });
                break;
            }
        }
    }

    if report.status == "running" {
        report.status = if report.warnings.is_empty() {
            "completed".into()
        } else {
            "completed-with-warnings".into()
        };
    }
    report.finished_ms = time::now_ms();
    journal(
        store,
        &format!(
            "recovery-end\t{}\t{}\t{}\t{}",
            plan.id, report.status, report.restored, report.failed
        ),
    )?;
    Ok(report)
}

/// Replace an original file, after storing a checkpoint of its current content.
///
/// This is the destructive mode. It is never the default.
pub fn replace_original(
    store: &Store,
    meta: &mut Meta,
    plan: &Plan,
    approve: bool,
) -> Result<RecoveryReport> {
    if !approve {
        return Err(Error::Conflict(
            "in-place recovery needs explicit approval (pass --yes --in-place)".into(),
        ));
    }
    let stale = plan::revalidate(store, plan);
    if !stale.is_empty() {
        return Err(Error::Conflict(format!(
            "plan {} is stale: {}",
            plan.id,
            stale.join("; ")
        )));
    }
    let mut report = RecoveryReport::new(plan, Path::new("in-place"));
    for op in &plan.ops {
        // Checkpoint first: the current bytes must be recoverable.
        if op.abs_path.is_file() {
            match store.put_file(&op.abs_path) {
                Ok((digest, size)) => {
                    journal(
                        store,
                        &format!(
                            "checkpoint\t{}\t{}\t{}\t{}",
                            plan.id,
                            crate::model::enc(&op.resource),
                            digest,
                            size
                        ),
                    )?;
                }
                Err(e) => {
                    report.status = "failed".into();
                    report.steps.push(StepOutcome {
                        resource: op.resource.clone(),
                        destination: op.abs_path.clone(),
                        ok: false,
                        message: format!("checkpoint failed, nothing changed: {e}"),
                        bytes: 0,
                    });
                    report.finished_ms = time::now_ms();
                    return Ok(report);
                }
            }
        }
        match store.copy_object_to(&op.target_hash, &op.abs_path) {
            Ok(bytes) => {
                let verified = crate::hash::hash_file(&op.abs_path)
                    .map(|h| h == op.target_hash)
                    .unwrap_or(false);
                if !verified {
                    report.failed += 1;
                    report.status = "failed".into();
                    report.steps.push(StepOutcome {
                        resource: op.resource.clone(),
                        destination: op.abs_path.clone(),
                        ok: false,
                        message: "restored file failed verification".into(),
                        bytes,
                    });
                    break;
                }
                report.restored += 1;
                report.verified += 1;
                report.steps.push(StepOutcome {
                    resource: op.resource.clone(),
                    destination: op.abs_path.clone(),
                    ok: true,
                    message: "replaced and verified".into(),
                    bytes,
                });
                let mut spec =
                    NewEvent::new(EventKind::Restored, &op.resource, &op.abs_path.to_string_lossy());
                spec.new_hash = Some(op.target_hash.clone());
                spec.reversibility = Reversibility::Reversible;
                spec.origin = "recovery-in-place".into();
                meta.record(store, spec)?;
            }
            Err(e) => {
                report.failed += 1;
                report.status = "failed".into();
                report.steps.push(StepOutcome {
                    resource: op.resource.clone(),
                    destination: op.abs_path.clone(),
                    ok: false,
                    message: e.to_string(),
                    bytes: 0,
                });
                break;
            }
        }
    }
    if report.status == "running" {
        report.status = "completed".into();
    }
    report.finished_ms = time::now_ms();
    Ok(report)
}

fn safe_join(root: &Path, rel: &str) -> Result<PathBuf> {
    let rel_path = Path::new(rel);
    if rel_path.is_absolute()
        || rel_path
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(Error::Conflict(format!(
            "refusing to restore unsafe relative path: {rel}"
        )));
    }
    Ok(root.join(rel_path))
}

pub fn journal(store: &Store, line: &str) -> Result<()> {
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(store.journal_path())?;
    file.write_all(line.as_bytes())?;
    file.write_all(b"\n")?;
    file.flush()?;
    file.sync_data()?;
    Ok(())
}
