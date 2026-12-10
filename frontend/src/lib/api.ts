// Typed contract between the React interface and the REVERSA host.
//
// The host is a Tauri application that exposes one command per function below.
// Commands must call reversa-core; the frontend never touches the filesystem.
//
// When the interface runs in a plain browser (no Tauri), `available()` is false
// and every call throws `BackendUnavailable`. Screens must show the offline
// state; they must never invent data.

export class BackendUnavailable extends Error {
  constructor() {
    super(
      "The REVERSA engine is not connected. Start the desktop application, or read the setup notes in frontend/README.md.",
    );
    this.name = "BackendUnavailable";
  }
}

type TauriGlobal = {
  core?: { invoke?: (cmd: string, args?: Record<string, unknown>) => Promise<unknown> };
};

function tauri(): TauriGlobal | undefined {
  return (globalThis as unknown as { __TAURI__?: TauriGlobal }).__TAURI__;
}

export function engineAvailable(): boolean {
  return typeof tauri()?.core?.invoke === "function";
}

async function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const fn = tauri()?.core?.invoke;
  if (!fn) throw new BackendUnavailable();
  return (await fn(cmd, args)) as T;
}

function messageOf(error: unknown): string {
  if (error instanceof BackendUnavailable) return error.message;
  if (typeof error === "string") return error;
  if (error instanceof Error) return error.message;
  return "Unknown error";
}

export type Result<T> = { ok: true; data: T } | { ok: false; error: string; offline: boolean };

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<Result<T>> {
  try {
    return { ok: true, data: await invoke<T>(cmd, args) };
  } catch (error) {
    return {
      ok: false,
      error: messageOf(error),
      offline: error instanceof BackendUnavailable,
    };
  }
}

export type Reversibility = "reversible" | "compensatable" | "irreversible" | "unknown";

export type EventKind =
  | "created"
  | "modified"
  | "deleted"
  | "renamed"
  | "moved"
  | "metadata-changed"
  | "restored"
  | "verified";

export interface Status {
  home: string;
  monitoring: "idle" | "armed" | "stopped";
  watched_roots: number;
  resources: number;
  events: number;
  last_event_at: string;
  objects: number;
  object_bytes: number;
  warnings: string[];
}

export interface Watch {
  id: string;
  path: string;
  added_ms: number;
}

export interface EventRow {
  id: string;
  seq: number;
  kind: EventKind;
  resource: string;
  path: string;
  hash: string | null;
  at: string;
  reversibility: Reversibility;
  confidence: number;
  origin?: string;
  previous_path?: string | null;
  previous_hash?: string | null;
  content_available?: boolean;
}

export interface VersionRow {
  hash: string;
  event: string;
  at: string;
  stored: boolean;
}

export interface ResourceRow {
  resource: string;
  path: string;
  deleted: boolean;
  current_hash: string | null;
  last_event_id: string;
  last_at: string;
  versions: number;
  reversibility: Reversibility;
}

export interface Conflict {
  resource: string;
  kind: string;
  detail: string;
}

export interface PlanOperation {
  resource: string;
  relative_path: string;
  target_hash: string;
  current_hash: string | null;
  current_exists: boolean;
  bytes: number;
  content_stored: boolean;
}

export interface Plan {
  plan_id: string;
  state: "ready" | "needs-review" | "blocked";
  resource: string;
  target_event: string;
  target_hash: string;
  target_at: string;
  expected_bytes: number;
  conflicts: Conflict[];
  operations: PlanOperation[];
  missing_objects: string[];
  notes: string[];
}

export interface RecoveryStep {
  resource: string;
  destination: string;
  ok: boolean;
  message: string;
  bytes: number;
}

export interface RecoveryReport {
  status: string;
  plan_id: string;
  destination: string;
  restored: number;
  failed: number;
  verified: number;
  started_ms: number;
  finished_ms: number;
  steps: RecoveryStep[];
  warnings: string[];
}

export interface VerifyReport {
  status: "ok" | "failed";
  checked: number;
  valid: number;
  bytes: number;
  duration_ms: number;
  missing: string[];
  corrupted: string[];
}

export interface StorageStatus {
  path: string;
  objects: number;
  bytes: number;
  referenced_by_events: number;
  unreferenced: number;
}

export interface GcReport {
  dry_run: boolean;
  objects: number;
  referenced: number;
  unreferenced: number;
  candidates: number;
  candidate_bytes: number;
  deleted: number;
  freed_bytes: number;
  candidates_list: string[];
  notes: string[];
}

export interface Config {
  quota_bytes: number;
  retention_days: number;
  interval_ms: number;
  default_destination: string | null;
  language: string;
  warnings: string[];
}

export interface DoctorReport {
  status: "ok" | "attention";
  home: string;
  checks: { check: string; result: string }[];
  problems: string[];
}

export const api = {
  status: () => call<Status>("status"),
  events: (limit = 100, resource?: string) =>
    call<{ events: EventRow[] }>("history", { limit, resource: resource ?? null }),
  resources: () => call<{ resources: ResourceRow[] }>("resources"),
  inspectResource: (resource: string) =>
    call<{ resource: string; path?: string; versions: VersionRow[] }>("inspect", { target: resource }),
  watches: () => call<{ watches: Watch[] }>("watch_list"),
  addWatch: (path: string) => call<{ watch_id: string; path: string }>("watch_add", { path }),
  removeWatch: (id: string) => call<{ watch_id: string }>("watch_remove", { id }),
  monitor: (action: "start" | "stop") => call<{ monitoring: string }>("monitor", { action }),
  createPlan: (resource: string, target: string) =>
    call<Plan>("plan_create", { resource, target }),
  plan: (planId: string) => call<Plan>("plan_show", { planId }),
  plans: () => call<{ plans: string[] }>("plan_list"),
  recover: (planId: string, destination: string) =>
    call<RecoveryReport>("recover", { planId, destination, approve: true }),
  verify: () => call<VerifyReport>("verify"),
  storage: () => call<StorageStatus>("storage"),
  gc: (confirm: boolean) => call<GcReport>("gc", { confirm }),
  config: () => call<Config>("config_show"),
  setConfig: (key: string, value: string) =>
    call<{ message: string }>("config_set", { key, value }),
  doctor: () => call<DoctorReport>("doctor"),
};

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) return "—";
  const units = ["B", "KB", "MB", "GB", "TB"];
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return unit === 0 ? `${bytes} B` : `${value.toFixed(1)} ${units[unit]}`;
}

export function shortHash(hash: string | null | undefined): string {
  if (!hash) return "—";
  return hash.slice(0, 12);
}
