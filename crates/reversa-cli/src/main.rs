//! REVERSA command-line interface.
//!
//! Every command is a thin layer over `reversa-core`. Exit codes:
//! 0 success, 1 runtime error, 2 usage error, 3 conflict or stale plan,
//! 4 integrity failure.

use reversa_core::config::Config;
use reversa_core::integrity;
use reversa_core::json::{self, Object};
use reversa_core::lock::WriterLock;
use reversa_core::meta::{Meta, NewEvent};
use reversa_core::model::{human_bytes, EventKind};
use reversa_core::store::Store;
use reversa_core::time;
use reversa_core::{gc, plan, recovery};
use reversa_core::{Error, Result};
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant};

const VERSION: &str = env!("CARGO_PKG_VERSION");

struct Args {
    positional: Vec<String>,
    values: HashMap<String, String>,
    switches: Vec<String>,
}

impl Args {
    fn parse(raw: &[String]) -> Args {
        let mut positional = Vec::new();
        let mut values = HashMap::new();
        let mut switches = Vec::new();
        let mut i = 0;
        while i < raw.len() {
            let token = &raw[i];
            if let Some(flag) = token.strip_prefix("--") {
                let next = raw.get(i + 1);
                match next {
                    Some(v) if !v.starts_with("--") => {
                        values.insert(flag.to_string(), v.clone());
                        i += 2;
                    }
                    _ => {
                        switches.push(flag.to_string());
                        i += 1;
                    }
                }
            } else {
                positional.push(token.clone());
                i += 1;
            }
        }
        Args {
            positional,
            values,
            switches,
        }
    }

    fn has(&self, name: &str) -> bool {
        self.switches.iter().any(|s| s == name)
    }

    fn value(&self, name: &str) -> Option<&str> {
        self.values.get(name).map(|s| s.as_str())
    }

    fn json(&self) -> bool {
        self.has("json")
    }
}

fn main() -> ExitCode {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let args = Args::parse(&raw);
    match run(&args) {
        Ok(code) => code,
        Err(e) => {
            report_error(&e, args.json());
            match e {
                Error::Conflict(_) => ExitCode::from(3),
                Error::Integrity(_) => ExitCode::from(4),
                _ => ExitCode::from(1),
            }
        }
    }
}

fn report_error(e: &Error, as_json: bool) {
    if as_json {
        let mut o = Object::new();
        o.str_field("status", "error").str_field("error", &e.to_string());
        println!("{}", o.finish());
    } else {
        eprintln!("error: {e}");
    }
}

fn usage() -> String {
    format!(
        "REVERSA {VERSION} - local filesystem history and recovery\n\
\n\
Usage: reversa <command> [options]\n\
\n\
  status                      show monitoring and storage status\n\
  watch add <path>            start tracking a directory\n\
  watch list                  list watched directories\n\
  watch remove <id>           stop tracking a directory\n\
  monitor start               scan changes in the foreground\n\
  monitor stop                ask a running monitor to stop\n\
  history [--resource <key>]  show recorded events\n\
  resources                   list recorded resources\n\
  inspect <event|resource>    show details for one event or resource\n\
  plan --resource <key> --target <event-id>   build a recovery plan\n\
  plan --watch <id> --target <event-id>       build plans for a whole folder\n\
  plan show <plan-id>         show a saved plan\n\
  plan list                   list saved plans\n\
  recover <plan-id> --dest <dir> --yes        restore into a new directory\n\
  verify                      re-hash every stored object\n\
  storage status              show storage usage\n\
  gc [--yes]                  report or remove unreferenced objects\n\
  config show                 show settings\n\
  config set <key> <value>    change one setting\n\
  plan batch list             list multi-file batches\n\
  recover --batch <id> --dest <dir> --yes     restore a whole folder\n\
  doctor [--export <file>]    check the local installation\n\
\n\
Global: --json  --home <dir>\n"
    )
}

fn open_store(args: &Args) -> Result<Store> {
    let root = match args.value("home") {
        Some(p) => PathBuf::from(p),
        None => Store::default_root(),
    };
    Store::open(root)
}

fn run(args: &Args) -> Result<ExitCode> {
    let Some(command) = args.positional.first() else {
        print!("{}", usage());
        return Ok(ExitCode::from(2));
    };
    match command.as_str() {
        "version" | "--version" | "-V" => {
            println!("reversa {VERSION}");
            Ok(ExitCode::SUCCESS)
        }
        "help" | "--help" | "-h" => {
            print!("{}", usage());
            Ok(ExitCode::SUCCESS)
        }
        "status" => cmd_status(args),
        "watch" => cmd_watch(args),
        "monitor" => cmd_monitor(args),
        "history" => cmd_history(args),
        "resources" => cmd_resources(args),
        "inspect" => cmd_inspect(args),
        "plan" => cmd_plan(args),
        "recover" => cmd_recover(args),
        "verify" => cmd_verify(args),
        "storage" => cmd_storage(args),
        "gc" => cmd_gc(args),
        "config" => cmd_config(args),
        "doctor" => cmd_doctor(args),
        other => Err(Error::Msg(format!(
            "unknown command '{other}'. Run 'reversa help'."
        ))),
    }
}

fn monitor_state(store: &Store) -> bool {
    store.metadata_dir().join("monitor.stop").is_file()
}

fn cmd_status(args: &Args) -> Result<ExitCode> {
    let store = open_store(args)?;
    let (meta, warnings) = Meta::load(&store)?;
    let stats = store.stats()?;
    let resources = meta.resources();
    let last = meta.events.last();
    if args.json() {
        let mut o = Object::new();
        o.str_field("status", "ok")
            .str_field("home", &store.root().to_string_lossy())
            .str_field(
                "monitoring",
                if meta.watches.is_empty() {
                    "idle"
                } else if monitor_state(&store) {
                    "stopped"
                } else {
                    "armed"
                },
            )
            .num("watched_roots", meta.watches.len() as u64)
            .num("resources", resources.len() as u64)
            .num("events", meta.events.len() as u64)
            .str_field("last_event_at", &last.map(|e| time::format_iso(e.ts_ms)).unwrap_or_default())
            .num("objects", stats.objects as u64)
            .num("object_bytes", stats.bytes)
            .raw("warnings", &json::strings(&warnings));
        println!("{}", o.finish());
        return Ok(ExitCode::SUCCESS);
    }
    println!("REVERSA {VERSION}");
    println!("Home:         {}", store.root().display());
    println!(
        "Monitoring:   {}",
        if meta.watches.is_empty() {
            "no watched directories"
        } else if monitor_state(&store) {
            "stop requested"
        } else {
            "ready"
        }
    );
    println!("Watched:      {} director{}", meta.watches.len(), if meta.watches.len() == 1 { "y" } else { "ies" });
    println!("Resources:    {}", resources.len());
    println!("Events:       {}", meta.events.len());
    println!("Storage:      {}", stats.human());
    if let Some(last) = last {
        println!("Last event:   {} {}", time::format_iso(last.ts_ms), last.kind.human());
    }
    for w in &meta.watches {
        println!("  [{}] {}", w.id, w.path.display());
    }
    for warning in &warnings {
        println!("warning: {warning}");
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_watch(args: &Args) -> Result<ExitCode> {
    let store = open_store(args)?;
    let (mut meta, _) = Meta::load(&store)?;
    let sub = args.positional.get(1).map(|s| s.as_str()).unwrap_or("list");
    match sub {
        "add" => {
            let path = args
                .positional
                .get(2)
                .ok_or_else(|| Error::Msg("watch add needs a path".into()))?;
            let watch = meta.add_watch(&store, &PathBuf::from(path))?;
            if args.json() {
                let mut o = Object::new();
                o.str_field("status", "ok")
                    .str_field("watch_id", &watch.id)
                    .str_field("path", &watch.path.to_string_lossy());
                println!("{}", o.finish());
            } else {
                println!("watching [{}] {}", watch.id, watch.path.display());
            }
            Ok(ExitCode::SUCCESS)
        }
        "list" => {
            if args.json() {
                let items: Vec<String> = meta
                    .watches
                    .iter()
                    .map(|w| {
                        let mut o = Object::new();
                        o.str_field("id", &w.id)
                            .str_field("path", &w.path.to_string_lossy())
                            .num("added_ms", w.added_ms);
                        o.finish()
                    })
                    .collect();
                println!("{{\"status\":\"ok\",\"watches\":[{}]}}", items.join(","));
            } else if meta.watches.is_empty() {
                println!("no watched directories yet. Add one with: reversa watch add <path>");
            } else {
                for w in &meta.watches {
                    println!("[{}] {}  (since {})", w.id, w.path.display(), time::format_iso(w.added_ms));
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        "remove" => {
            let id = args
                .positional
                .get(2)
                .ok_or_else(|| Error::Msg("watch remove needs a watch id".into()))?;
            let removed = meta.remove_watch(&store, id)?;
            println!("stopped watching [{}] {}", removed.id, removed.path.display());
            Ok(ExitCode::SUCCESS)
        }
        other => Err(Error::Msg(format!(
            "unknown watch action '{other}'. Use add, list or remove."
        ))),
    }
}

fn cmd_monitor(args: &Args) -> Result<ExitCode> {
    let store = open_store(args)?;
    let sub = args.positional.get(1).map(|s| s.as_str()).unwrap_or("start");
    match sub {
        "start" => {
            let mut monitor = reversa_core::watch::Monitor::new(store.clone())?;
            if monitor.meta.watches.is_empty() {
                return Err(Error::Msg(
                    "no watched directories. Add one first: reversa watch add <path>".into(),
                ));
            }
            let stop_file = store.metadata_dir().join("monitor.stop");
            let _ = std::fs::remove_file(&stop_file);
            if monitor.meta.events.is_empty() {
                let primed = monitor.prime()?;
                for warning in &primed.warnings {
                    eprintln!("warning: {warning}");
                }
                println!("baseline recorded for {} file(s)", primed.events.len());
            }
            let config = Config::load(&store)?;
            for warning in &config.warnings {
                eprintln!("warning: {warning}");
            }
            let interval = args
                .value("interval")
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(config.interval_ms)
                .max(100);
            let ticks = args.value("ticks").and_then(|v| v.parse::<u64>().ok());
            let _lock = WriterLock::acquire(&store, "monitor")?;
            let started = Instant::now();
            println!(
                "monitoring {} director{} every {} ms. Press Ctrl+C to stop.",
                monitor.meta.watches.len(),
                if monitor.meta.watches.len() == 1 { "y" } else { "ies" },
                interval
            );
            let stop_path = stop_file.clone();
            monitor.run(Duration::from_millis(interval), ticks, move || {
                stop_path.is_file() && started.elapsed() > Duration::from_millis(200)
            })?;
            let _ = std::fs::remove_file(&stop_file);
            println!("monitor stopped");
            Ok(ExitCode::SUCCESS)
        }
        "stop" => {
            let stop_file = store.metadata_dir().join("monitor.stop");
            std::fs::write(&stop_file, b"stop\n")?;
            println!("stop requested. A running monitor finishes its current scan, then exits.");
            Ok(ExitCode::SUCCESS)
        }
        "status" => {
            let (meta, _) = Meta::load(&store)?;
            println!(
                "{} watched director{}; {} events recorded; stop requested: {}",
                meta.watches.len(),
                if meta.watches.len() == 1 { "y" } else { "ies" },
                meta.events.len(),
                monitor_state(&store)
            );
            Ok(ExitCode::SUCCESS)
        }
        other => Err(Error::Msg(format!(
            "unknown monitor action '{other}'. Use start, stop or status."
        ))),
    }
}

fn cmd_history(args: &Args) -> Result<ExitCode> {
    let store = open_store(args)?;
    let (meta, _) = Meta::load(&store)?;
    let filter = args.value("resource");
    let limit = args
        .value("limit")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(50);
    let mut rows: Vec<_> = meta
        .events
        .iter()
        .filter(|e| filter.map(|f| &e.resource == f || e.path.contains(f)).unwrap_or(true))
        .rev()
        .take(limit)
        .collect();
    rows.reverse();
    if args.json() {
        let items: Vec<String> = rows
            .iter()
            .map(|e| {
                let mut o = Object::new();
                o.str_field("id", &e.id)
                    .num("seq", e.seq)
                    .str_field("kind", e.kind.as_str())
                    .str_field("resource", &e.resource)
                    .str_field("path", &e.path)
                    .opt_str("hash", e.new_hash.as_deref())
                    .str_field("at", &time::format_iso(e.ts_ms))
                    .str_field("reversibility", e.reversibility.as_str())
                    .num("confidence", e.confidence as u64);
                o.finish()
            })
            .collect();
        println!("{{\"status\":\"ok\",\"events\":[{}]}}", items.join(","));
        return Ok(ExitCode::SUCCESS);
    }
    if rows.is_empty() {
        println!("no events recorded yet. Add a directory and run: reversa monitor start");
        return Ok(ExitCode::SUCCESS);
    }
    for ev in rows {
        println!(
            "{}  {:<8} {:<17} {}  [{}]",
            time::format_iso(ev.ts_ms),
            ev.id,
            ev.kind.human(),
            ev.path,
            ev.reversibility.human()
        );
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_resources(args: &Args) -> Result<ExitCode> {
    let store = open_store(args)?;
    let (meta, _) = Meta::load(&store)?;
    let rows = meta.resources();
    if args.json() {
        let items: Vec<String> = rows
            .iter()
            .map(|r| {
                let mut o = Object::new();
                o.str_field("resource", &r.resource)
                    .str_field("path", &r.path)
                    .bool_field("deleted", r.deleted)
                    .opt_str("current_hash", r.current_hash.as_deref())
                    .str_field("last_event_id", &r.last_event_id)
                    .str_field("last_at", &time::format_iso(r.last_ts_ms))
                    .num("versions", r.versions as u64)
                    .str_field("reversibility", r.reversibility.as_str());
                o.finish()
            })
            .collect();
        println!("{{\"status\":\"ok\",\"resources\":[{}]}}", items.join(","));
        return Ok(ExitCode::SUCCESS);
    }
    if rows.is_empty() {
        println!("no resources recorded yet");
        return Ok(ExitCode::SUCCESS);
    }
    for r in rows {
        println!(
            "{}  {}  [{}]  {} version(s)  {}",
            if r.deleted { "deleted" } else { "present" },
            r.path,
            r.reversibility.human(),
            r.versions,
            time::format_iso(r.last_ts_ms)
        );
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_inspect(args: &Args) -> Result<ExitCode> {
    let store = open_store(args)?;
    let (meta, _) = Meta::load(&store)?;
    let target = args
        .positional
        .get(1)
        .ok_or_else(|| Error::Msg("inspect needs an event id or resource key".into()))?;

    if let Some(ev) = meta.find(target) {
        if args.json() {
            let mut o = Object::new();
            o.str_field("status", "ok")
                .str_field("id", &ev.id)
                .num("seq", ev.seq)
                .str_field("kind", ev.kind.as_str())
                .str_field("resource", &ev.resource)
                .str_field("path", &ev.path)
                .opt_str("previous_hash", ev.prev_hash.as_deref())
                .opt_str("hash", ev.new_hash.as_deref())
                .opt_str("previous_path", ev.prev_path.as_deref())
                .str_field("at", &time::format_iso(ev.ts_ms))
                .str_field("origin", &ev.origin)
                .str_field("reversibility", ev.reversibility.as_str())
                .num("confidence", ev.confidence as u64)
                .bool_field(
                    "content_available",
                    ev.new_hash.as_deref().map(|h| store.has_object(h)).unwrap_or(false),
                );
            println!("{}", o.finish());
            return Ok(ExitCode::SUCCESS);
        }
        println!("Event {}", ev.id);
        println!("  kind:          {}", ev.kind.human());
        println!("  resource:      {}", ev.resource);
        println!("  path:          {}", ev.path);
        if let Some(p) = &ev.prev_path {
            println!("  previous path: {p}");
        }
        if let Some(h) = &ev.prev_hash {
            println!("  previous hash: {h}");
        }
        if let Some(h) = &ev.new_hash {
            let available = if store.has_object(h) { "stored" } else { "missing" };
            println!("  hash:          {h} ({available})");
        }
        println!("  time:          {}", time::format_iso(ev.ts_ms));
        println!("  origin:        {}", ev.origin);
        println!("  confidence:    {}%", ev.confidence);
        println!("  reversibility: {}", ev.reversibility.human());
        return Ok(ExitCode::SUCCESS);
    }

    // Treat the argument as a resource key.
    let key = if target.contains(':') {
        target.to_string()
    } else {
        meta.resources()
            .into_iter()
            .find(|r| r.path == *target || r.resource.ends_with(&format!(":{target}")))
            .map(|r| r.resource)
            .ok_or_else(|| Error::NotFound(format!("resource {target}")))?
    };
    let versions = meta.versions_for(&key);
    let latest = meta.latest(&key);
    if args.json() {
        let mut o = Object::new();
        o.str_field("status", "ok").str_field("resource", &key);
        if let Some(l) = latest {
            o.str_field("path", &l.path)
                .str_field("last_event", &l.id)
                .str_field("at", &time::format_iso(l.ts_ms))
                .str_field("reversibility", l.reversibility.as_str());
        }
        let items: Vec<String> = versions
            .iter()
            .map(|v| {
                let mut vo = Object::new();
                vo.str_field("hash", &v.hash)
                    .str_field("event", &v.event_id)
                    .str_field("at", &time::format_iso(v.ts_ms))
                    .bool_field("stored", store.has_object(&v.hash));
                vo.finish()
            })
            .collect();
        o.raw("versions", &format!("[{}]", items.join(",")));
        println!("{}", o.finish());
        return Ok(ExitCode::SUCCESS);
    }
    println!("Resource {key}");
    if let Some(l) = latest {
        println!("  path:          {}", l.path);
        println!("  last event:    {} at {}", l.id, time::format_iso(l.ts_ms));
        println!("  status:        {}", if l.kind == EventKind::Deleted { "deleted" } else { "present when last seen" });
    }
    println!("  versions:      {}", versions.len());
    for v in &versions {
        let state = if store.has_object(&v.hash) { "stored" } else { "missing" };
        println!(
            "    {}  {}  {}  [{}]",
            v.event_id,
            time::format_iso(v.ts_ms),
            human_bytes(store.object_size(&v.hash).unwrap_or(0)),
            state
        );
        println!("      hash {}", v.hash);
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_plan(args: &Args) -> Result<ExitCode> {
    let store = open_store(args)?;
    let sub = args.positional.get(1).map(|s| s.as_str());
    match sub {
        Some("show") => {
            let id = args
                .positional
                .get(2)
                .ok_or_else(|| Error::Msg("plan show needs a plan id".into()))?;
            let plan = plan::load(&store, id)?;
            if args.json() {
                println!("{}", plan_json(&store, &plan));
            } else {
                print_plan(&store, &plan);
            }
            Ok(ExitCode::SUCCESS)
        }
        Some("list") => {
            let ids = plan::list(&store)?;
            if args.json() {
                println!(
                    "{{\"status\":\"ok\",\"plans\":{}}}",
                    json::strings(&ids)
                );
            } else if ids.is_empty() {
                println!("no saved plans");
            } else {
                for id in ids {
                    println!("{id}");
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        Some("batch") => {
            let ids = plan::list_batches(&store)?;
            if args.json() {
                println!("{{\"status\":\"ok\",\"batches\":{}}}", json::strings(&ids));
            } else if ids.is_empty() {
                println!("no saved batches");
            } else {
                for id in ids {
                    println!("{id}");
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        _ => {
            if let Some(watch) = args.value("watch") {
                let target = args
                    .value("target")
                    .ok_or_else(|| Error::Msg("plan --watch needs --target <event-id>".into()))?;
                let (meta, _) = Meta::load(&store)?;
                let (batch, plans) = plan::create_batch(&store, &meta, watch, target)?;
                if args.json() {
                    let mut o = Object::new();
                    o.str_field("status", "ok")
                        .str_field("batch_id", &batch.id)
                        .str_field("watch", &batch.watch_id)
                        .num("target_seq", batch.target_seq)
                        .num("plans", plans.len() as u64)
                        .raw("plan_ids", &json::strings(&batch.plan_ids));
                    println!("{}", o.finish());
                } else {
                    println!("Batch {}", batch.id);
                    println!("  watch:       {}", batch.watch_id);
                    println!("  at sequence: {}", batch.target_seq);
                    println!("  plans:       {}", plans.len());
                    for p in &plans {
                        println!(
                            "    {}  {}  [{}]",
                            p.id,
                            p.resource,
                            p.status()
                        );
                    }
                    println!(
                        "Restore with: reversa recover --batch {} --dest <dir> --yes",
                        batch.id
                    );
                }
                return Ok(ExitCode::SUCCESS);
            }
            let resource = args
                .value("resource")
                .ok_or_else(|| Error::Msg("plan needs --resource <key> or --watch <id>".into()))?;
            let target = args
                .value("target")
                .ok_or_else(|| Error::Msg("plan needs --target <event-id>".into()))?;
            let (meta, _) = Meta::load(&store)?;
            let built = plan::create(&store, &meta, resource, target)?;
            let path = plan::save(&store, &built)?;
            if args.json() {
                println!("{}", plan_json(&store, &built));
            } else {
                print_plan(&store, &built);
                println!("saved: {}", path.display());
            }
            if built.status() == "blocked" {
                return Ok(ExitCode::from(3));
            }
            Ok(ExitCode::SUCCESS)
        }
    }
}

fn print_plan(store: &Store, plan: &plan::Plan) {
    println!("Plan {}", plan.id);
    println!("  status:        {}", plan.status());
    println!("  resource:      {}", plan.resource);
    println!("  target event:  {} ({})", plan.target_event_id, time::format_iso(plan.target_ts_ms));
    println!("  target hash:   {}", plan.target_hash);
    println!("  data needed:   {}", human_bytes(plan.expected_bytes()));
    for op in &plan.ops {
        println!(
            "  operation:     restore {} -> <dest>/{}",
            &op.target_hash[..12.min(op.target_hash.len())],
            op.rel
        );
        println!(
            "                 current file {}",
            match &op.current_hash {
                Some(h) => format!("differs ({})", &h[..12.min(h.len())]),
                None => "missing".to_string(),
            }
        );
        println!("                 reversibility: {}", op.reversibility.human());
    }
    if plan.conflicts.is_empty() {
        println!("  conflicts:     none detected");
    } else {
        println!("  conflicts:");
        for c in &plan.conflicts {
            println!("    - {}: {}", c.kind, c.detail);
        }
    }
    if !plan.missing_objects.is_empty() {
        println!("  missing objects:");
        for m in &plan.missing_objects {
            let state = if store.has_object(m) { "present" } else { "missing" };
            println!("    - {m} ({state})");
        }
    }
    for note in &plan.notes {
        println!("  note: {note}");
    }
}

fn plan_json(store: &Store, plan: &plan::Plan) -> String {
    let mut o = Object::new();
    o.str_field("status", "ok")
        .str_field("plan_id", &plan.id)
        .str_field("state", plan.status())
        .str_field("resource", &plan.resource)
        .str_field("target_event", &plan.target_event_id)
        .str_field("target_hash", &plan.target_hash)
        .str_field("target_at", &time::format_iso(plan.target_ts_ms))
        .num("expected_bytes", plan.expected_bytes());
    let conflicts: Vec<String> = plan
        .conflicts
        .iter()
        .map(|c| {
            let mut co = Object::new();
            co.str_field("resource", &c.resource)
                .str_field("kind", &c.kind)
                .str_field("detail", &c.detail);
            co.finish()
        })
        .collect();
    o.raw("conflicts", &format!("[{}]", conflicts.join(",")));
    let ops: Vec<String> = plan
        .ops
        .iter()
        .map(|op| {
            let mut opo = Object::new();
            opo.str_field("resource", &op.resource)
                .str_field("relative_path", &op.rel)
                .str_field("target_hash", &op.target_hash)
                .opt_str("current_hash", op.current_hash.as_deref())
                .bool_field("current_exists", op.current_exists)
                .num("bytes", op.bytes)
                .bool_field("content_stored", store.has_object(&op.target_hash));
            opo.finish()
        })
        .collect();
    o.raw("operations", &format!("[{}]", ops.join(",")));
    o.raw("missing_objects", &json::strings(&plan.missing_objects));
    o.raw("notes", &json::strings(&plan.notes));
    o.finish()
}

fn cmd_recover(args: &Args) -> Result<ExitCode> {
    let store = open_store(args)?;
    let _lock = WriterLock::acquire(&store, "recovery")?;
    if let Some(batch_id) = args.value("batch") {
        return recover_batch(args, &store, batch_id);
    }
    let plan_id = args
        .positional
        .get(1)
        .ok_or_else(|| Error::Msg("recover needs a plan id or --batch <batch-id>".into()))?;
    let mut plan = plan::load(&store, plan_id)?;
    let approve = args.has("yes");
    let in_place = args.has("in-place");
    let mut meta = Meta::load(&store)?.0;

    // Rebuild the plan from the log so a hand-edited plan file cannot widen it.
    match plan::create(&store, &meta, &plan.resource, &plan.target_event_id) {
        Ok(fresh) => {
            if fresh.ops != plan.ops || fresh.target_hash != plan.target_hash {
                return Err(Error::Conflict(
                    "stored plan does not match the recorded history; rebuild it with 'plan'".into(),
                ));
            }
            plan = fresh;
        }
        Err(e) => return Err(Error::Conflict(format!("cannot rebuild plan: {e}"))),
    }

    let report = if in_place {
        recovery::replace_original(&store, &mut meta, &plan, approve)?
    } else {
        let dest = args
            .value("dest")
            .ok_or_else(|| Error::Msg("recover needs --dest <dir>".into()))?;
        recovery::execute_to_destination(&store, &mut meta, &plan, &PathBuf::from(dest), approve)?
    };

    if args.json() {
        let mut o = Object::new();
        o.str_field("status", &report.status)
            .str_field("plan_id", &report.plan_id)
            .str_field("destination", &report.destination.to_string_lossy())
            .num("restored", report.restored as u64)
            .num("failed", report.failed as u64)
            .num("verified", report.verified as u64)
            .num("started_ms", report.started_ms)
            .num("finished_ms", report.finished_ms);
        let steps: Vec<String> = report
            .steps
            .iter()
            .map(|s| {
                let mut so = Object::new();
                so.str_field("resource", &s.resource)
                    .str_field("destination", &s.destination.to_string_lossy())
                    .bool_field("ok", s.ok)
                    .str_field("message", &s.message)
                    .num("bytes", s.bytes);
                so.finish()
            })
            .collect();
        o.raw("steps", &format!("[{}]", steps.join(",")));
        o.raw("warnings", &json::strings(&report.warnings));
        println!("{}", o.finish());
    } else {
        println!("Recovery {}: {}", report.plan_id, report.human_status());
        println!("Destination: {}", report.destination.display());
        for step in &report.steps {
            println!(
                "  [{}] {} -> {} ({})",
                if step.ok { "ok" } else { "failed" },
                step.resource,
                step.destination.display(),
                step.message
            );
        }
        println!(
            "Restored {} file(s), verified {}, failed {}",
            report.restored, report.verified, report.failed
        );
        for warning in &report.warnings {
            println!("warning: {warning}");
        }
    }
    if report.failed > 0 {
        return Ok(ExitCode::from(1));
    }
    Ok(ExitCode::SUCCESS)
}

fn recover_batch(args: &Args, store: &Store, batch_id: &str) -> Result<ExitCode> {
    let batch = plan::load_batch(store, batch_id)?;
    let dest = args
        .value("dest")
        .ok_or_else(|| Error::Msg("recover --batch needs --dest <dir>".into()))?;
    let approve = args.has("yes");
    if !approve {
        return Err(Error::Conflict(
            "batch recovery needs explicit approval (pass --yes after reviewing the plans)".into(),
        ));
    }
    let mut meta = Meta::load(store)?.0;
    let mut done = 0usize;
    let mut failed = 0usize;
    let mut reports: Vec<String> = Vec::new();
    for plan_id in &batch.plan_ids {
        let mut plan = plan::load(store, plan_id)?;
        match plan::create(store, &meta, &plan.resource, &plan.target_event_id) {
            Ok(fresh) => plan = fresh,
            Err(e) => {
                failed += 1;
                eprintln!("error: {plan_id} cannot be rebuilt: {e}");
                continue;
            }
        }
        let report = recovery::execute_to_destination(
            store,
            &mut meta,
            &plan,
            &PathBuf::from(dest),
            true,
        )?;
        if report.failed > 0 {
            failed += 1;
        }
        done += report.restored;
        if args.json() {
            let mut o = Object::new();
            o.str_field("plan_id", &report.plan_id)
                .str_field("status", &report.status)
                .num("restored", report.restored as u64)
                .num("failed", report.failed as u64);
            reports.push(o.finish());
        } else {
            println!(
                "  {} -> {} ({} restored, {} failed)",
                report.plan_id,
                report.human_status(),
                report.restored,
                report.failed
            );
        }
        if report.failed > 0 {
            break;
        }
    }
    if args.json() {
        let mut o = Object::new();
        o.str_field("status", if failed == 0 { "completed" } else { "failed" })
            .str_field("batch_id", batch_id)
            .num("plans", batch.plan_ids.len() as u64)
            .num("restored", done as u64)
            .num("failed_plans", failed as u64)
            .raw("reports", &format!("[{}]", reports.join(",")));
        println!("{}", o.finish());
    } else {
        println!(
            "Batch {batch_id}: {done} file(s) restored, {failed} plan(s) failed"
        );
    }
    if failed > 0 {
        return Ok(ExitCode::from(1));
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_gc(args: &Args) -> Result<ExitCode> {
    let store = open_store(args)?;
    let config = Config::load(&store)?;
    let (meta, _) = Meta::load(&store)?;
    let dry_run = !args.has("yes");
    let report = gc::collect(&store, &meta, config.retention_days, dry_run)?;
    if args.json() {
        let mut o = Object::new();
        o.str_field("status", "ok")
            .bool_field("dry_run", report.dry_run)
            .num("objects", report.objects as u64)
            .num("referenced", report.referenced as u64)
            .num("unreferenced", report.unreferenced as u64)
            .num("candidates", report.candidates.len() as u64)
            .num("candidate_bytes", report.candidate_bytes)
            .num("deleted", report.deleted as u64)
            .num("freed_bytes", report.freed_bytes)
            .raw("candidates_list", &json::strings(&report.candidates))
            .raw("notes", &json::strings(&report.notes));
        println!("{}", o.finish());
    } else {
        println!("{}", report.summary());
        for note in &report.notes {
            println!("note: {note}");
        }
        for digest in &report.candidates {
            println!("  candidate: {digest}");
        }
        if report.dry_run && !report.candidates.is_empty() {
            println!("Nothing was deleted. Re-run with --yes to delete the candidates.");
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_config(args: &Args) -> Result<ExitCode> {
    let store = open_store(args)?;
    let mut config = Config::load(&store)?;
    let sub = args.positional.get(1).map(|s| s.as_str()).unwrap_or("show");
    match sub {
        "show" => {
            if args.json() {
                let mut o = Object::new();
                o.str_field("status", "ok")
                    .num("quota_bytes", config.quota_bytes)
                    .num("retention_days", config.retention_days)
                    .num("interval_ms", config.interval_ms)
                    .opt_str(
                        "default_destination",
                        config
                            .default_destination
                            .as_ref()
                            .map(|p| p.to_string_lossy())
                            .as_deref(),
                    )
                    .str_field("language", &config.language)
                    .raw("warnings", &json::strings(&config.warnings));
                println!("{}", o.finish());
            } else {
                for (k, v) in config.describe() {
                    println!("{k:<20} {v}");
                }
                for w in &config.warnings {
                    println!("warning: {w}");
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        "set" => {
            let key = args
                .positional
                .get(2)
                .ok_or_else(|| Error::Msg("config set needs a key and a value".into()))?;
            let value = args
                .positional
                .get(3)
                .ok_or_else(|| Error::Msg("config set needs a value".into()))?;
            let effect = config.set(key, value)?;
            config.save(&store)?;
            println!("{effect}");
            Ok(ExitCode::SUCCESS)
        }
        other => Err(Error::Msg(format!(
            "unknown config action '{other}'. Use show or set."
        ))),
    }
}

fn cmd_verify(args: &Args) -> Result<ExitCode> {
    let store = open_store(args)?;
    let report = integrity::verify_all(&store)?;
    integrity::record(&store, &report)?;
    if args.json() {
        let mut o = Object::new();
        o.str_field("status", if report.ok() { "ok" } else { "failed" })
            .num("checked", report.checked as u64)
            .num("valid", report.valid as u64)
            .num("bytes", report.bytes)
            .num("duration_ms", report.finished_ms.saturating_sub(report.started_ms))
            .raw("missing", &json::strings(&report.missing))
            .raw("corrupted", &json::strings(&report.corrupted));
        println!("{}", o.finish());
    } else {
        println!("{}", report.summary());
        for m in &report.missing {
            println!("  missing:   {m}");
        }
        for c in &report.corrupted {
            println!("  corrupted: {c}");
        }
        println!(
            "Verification took {} ms",
            report.finished_ms.saturating_sub(report.started_ms)
        );
    }
    if !report.ok() {
        return Ok(ExitCode::from(4));
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_storage(args: &Args) -> Result<ExitCode> {
    let store = open_store(args)?;
    let stats = store.stats()?;
    let objects = store.list_objects()?;
    let (meta, _) = Meta::load(&store)?;
    let referenced: Vec<String> = meta
        .events
        .iter()
        .filter_map(|e| e.new_hash.clone())
        .collect();
    let orphans = objects
        .iter()
        .filter(|o| !referenced.contains(o))
        .count();
    if args.json() {
        let mut o = Object::new();
        o.str_field("status", "ok")
            .str_field("path", &store.objects_dir().to_string_lossy())
            .num("objects", stats.objects as u64)
            .num("bytes", stats.bytes)
            .num("referenced_by_events", referenced.len() as u64)
            .num("unreferenced", orphans as u64);
        println!("{}", o.finish());
        return Ok(ExitCode::SUCCESS);
    }
    println!("Storage: {}", store.objects_dir().display());
    println!("Objects: {} ({})", stats.objects, human_bytes(stats.bytes));
    println!(
        "Referenced by events: {} ({} unreferenced)",
        referenced.len(),
        orphans
    );
    println!("No object was deleted. Garbage collection is not implemented yet.");
    Ok(ExitCode::SUCCESS)
}

fn cmd_doctor(args: &Args) -> Result<ExitCode> {
    let store = open_store(args)?;
    let (meta, warnings) = Meta::load(&store)?;
    let stats = store.stats()?;
    let mut problems: Vec<String> = Vec::new();
    let mut checks: Vec<(String, String)> = Vec::new();

    // Home directory writable.
    let probe = store.tmp_dir().join("doctor-probe");
    match std::fs::write(&probe, b"ok") {
        Ok(()) => {
            let _ = std::fs::remove_file(&probe);
            checks.push(("home writable".into(), "ok".into()));
        }
        Err(e) => problems.push(format!("home directory is not writable: {e}")),
    }

    checks.push(("version".into(), VERSION.into()));
    checks.push((
        "watched roots".into(),
        meta.watches.len().to_string(),
    ));
    checks.push(("events".into(), meta.events.len().to_string()));
    checks.push(("objects".into(), format!("{} ({})", stats.objects, human_bytes(stats.bytes))));

    for warning in &warnings {
        problems.push(warning.clone());
    }

    for w in &meta.watches {
        if !w.path.is_dir() {
            problems.push(format!("watched directory is missing: {}", w.path.display()));
        }
    }

    // Referenced content that is not stored.
    let mut missing_refs = Vec::new();
    for ev in &meta.events {
        if let Some(h) = &ev.new_hash {
            if !store.has_object(h) {
                missing_refs.push(format!("{} ({})", h, ev.id));
            }
        }
    }
    if !missing_refs.is_empty() {
        problems.push(format!(
            "{} referenced object(s) are missing: {}",
            missing_refs.len(),
            missing_refs.join(", ")
        ));
    }

    let report = integrity::verify_all(&store)?;
    checks.push(("integrity".into(), report.summary()));
    problems.extend(report.corrupted.iter().map(|h| format!("corrupted object: {h}")));

    if let Some(path) = args.value("export") {
        let redact = args.has("redact");
        let mut text = String::new();
        text.push_str(&format!("REVERSA diagnostic report\nversion: {VERSION}\n"));
        text.push_str(&format!("generated: {}\n", time::format_iso(time::now_ms())));
        let mut home = store.root().to_string_lossy().into_owned();
        if redact {
            home = "<home>".into();
        }
        text.push_str(&format!("home: {home}\n"));
        for (k, v) in &checks {
            text.push_str(&format!("{k}: {v}\n"));
        }
        for (i, w) in meta.watches.iter().enumerate() {
            let shown = if redact {
                format!("<watch-{}>", i + 1)
            } else {
                w.path.to_string_lossy().into_owned()
            };
            text.push_str(&format!("watch {}: {shown}\n", w.id));
        }
        if problems.is_empty() {
            text.push_str("problems: none\n");
        } else {
            for p in &problems {
                let line = if redact { "problem: <redacted>" } else { p.as_str() };
                text.push_str(&format!("problem: {line}\n"));
            }
        }
        std::fs::write(&path, text)?;
        println!("diagnostic report written to {path}");
    }

    if args.json() {
        let mut o = Object::new();
        o.str_field("status", if problems.is_empty() { "ok" } else { "attention" })
            .str_field("home", &store.root().to_string_lossy());
        let items: Vec<String> = checks
            .iter()
            .map(|(k, v)| {
                let mut co = Object::new();
                co.str_field("check", k).str_field("result", v);
                co.finish()
            })
            .collect();
        o.raw("checks", &format!("[{}]", items.join(",")));
        o.raw("problems", &json::strings(&problems));
        println!("{}", o.finish());
    } else {
        println!("REVERSA doctor");
        println!("Home: {}", store.root().display());
        for (k, v) in &checks {
            println!("  {k:<20} {v}");
        }
        if problems.is_empty() {
            println!("No problems found.");
        } else {
            println!("Problems:");
            for p in &problems {
                println!("  - {p}");
            }
        }
    }
    if !problems.is_empty() {
        return Ok(ExitCode::from(1));
    }
    Ok(ExitCode::SUCCESS)
}

#[allow(dead_code)]
fn sample_event() -> NewEvent {
    NewEvent::new(EventKind::Created, "w1:example.txt", "example.txt")
}
