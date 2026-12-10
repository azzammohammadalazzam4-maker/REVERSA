import { useEffect, useState } from "react";
import { api, formatBytes, shortHash } from "../lib/api";
import type { Plan, RecoveryReport } from "../lib/api";
import { useI18n } from "../lib/i18n";
import { Alert, Card, EmptyState, PageHeader, Pill } from "../components/ui";

export function Recovery({
  preset,
}: {
  preset: { resource: string; event: string } | null;
}) {
  const { t } = useI18n();
  const [resource, setResource] = useState(preset?.resource ?? "");
  const [event, setEvent] = useState(preset?.event ?? "");
  const [plan, setPlan] = useState<Plan | null>(null);
  const [destination, setDestination] = useState("");
  const [approved, setApproved] = useState(false);
  const [report, setReport] = useState<RecoveryReport | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [offline, setOffline] = useState(false);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (preset) {
      setResource(preset.resource);
      setEvent(preset.event);
      setPlan(null);
      setReport(null);
      setApproved(false);
    }
  }, [preset]);

  async function buildPlan() {
    setBusy(true);
    setError(null);
    const result = await api.createPlan(resource, event);
    setBusy(false);
    if (!result.ok) {
      setError(result.error);
      setOffline(result.offline);
      return;
    }
    setPlan(result.data);
    setReport(null);
    setApproved(false);
  }

  async function execute() {
    if (!plan) return;
    setBusy(true);
    setError(null);
    const result = await api.recover(plan.plan_id, destination);
    setBusy(false);
    if (!result.ok) {
      setError(result.error);
      setOffline(result.offline);
      return;
    }
    setReport(result.data);
  }

  const canExecute =
    plan !== null && plan.state !== "blocked" && approved && destination.trim() !== "" && !busy;

  return (
    <>
      <PageHeader title={t("recovery.title")} sub={t("recovery.sub")} />

      {offline ? <Alert tone="warn">{t("state.offline.body")}</Alert> : null}
      {error && !offline ? <Alert tone="bad">{error}</Alert> : null}

      <Card>
        <h2>{t("recovery.step1")}</h2>
        <div className="grid cols-2">
          <div className="field">
            <label htmlFor="resource">{t("common.resource")}</label>
            <input id="resource" value={resource} onChange={(e) => setResource(e.target.value)} placeholder="w1:notes/todo.txt" />
          </div>
          <div className="field">
            <label htmlFor="event">Event</label>
            <input id="event" value={event} onChange={(e) => setEvent(e.target.value)} placeholder="ev-000004" />
          </div>
        </div>
        <button className="btn primary" style={{ marginTop: 12 }} onClick={buildPlan} disabled={busy || !resource || !event}>
          {t("recovery.plan")}
        </button>
      </Card>

      {plan ? (
        <Card>
          <div style={{ display: "flex", justifyContent: "space-between", gap: 12, flexWrap: "wrap" }}>
            <h2 style={{ margin: 0 }}>{t("recovery.step2")}</h2>
            <Pill tone={plan.state === "ready" ? "ok" : plan.state === "blocked" ? "bad" : "warn"}>{plan.state}</Pill>
          </div>
          <div className="grid cols-4" style={{ marginTop: 16 }}>
            <div>
              <div className="metric-label">Plan</div>
              <div className="mono">{plan.plan_id}</div>
            </div>
            <div>
              <div className="metric-label">Target</div>
              <div>{plan.target_at.replace("T", " ").replace("Z", "")}</div>
            </div>
            <div>
              <div className="metric-label">{t("common.bytes")}</div>
              <div>{formatBytes(plan.expected_bytes)}</div>
            </div>
            <div>
              <div className="metric-label">{t("common.hash")}</div>
              <div className="mono">{shortHash(plan.target_hash)}</div>
            </div>
          </div>

          <h2 style={{ marginTop: 20 }}>{t("recovery.conflicts")}</h2>
          {plan.conflicts.length === 0 ? (
            <p className="muted">{t("recovery.noConflicts")}</p>
          ) : (
            <div style={{ display: "grid", gap: 6 }}>
              {plan.conflicts.map((conflict, index) => (
                <div key={index} style={{ display: "flex", gap: 8, alignItems: "baseline" }}>
                  <Pill tone="warn">{conflict.kind}</Pill>
                  <span className="muted">{conflict.detail}</span>
                </div>
              ))}
            </div>
          )}

          {plan.missing_objects.length > 0 ? (
            <Alert tone="bad">
              <strong>{t("recovery.missing")}: </strong>
              {plan.missing_objects.join(", ")}
            </Alert>
          ) : null}

          <h2 style={{ marginTop: 20 }}>{t("recovery.operations")}</h2>
          <table>
            <thead>
              <tr>
                <th>File</th>
                <th>{t("common.hash")}</th>
                <th>{t("common.bytes")}</th>
                <th>{t("common.status")}</th>
              </tr>
            </thead>
            <tbody>
              {plan.operations.map((op) => (
                <tr key={op.relative_path}>
                  <td className="mono">{op.relative_path}</td>
                  <td className="mono muted" title={op.target_hash}>{shortHash(op.target_hash)}</td>
                  <td>{formatBytes(op.bytes)}</td>
                  <td>{op.content_stored ? <Pill tone="ok">stored</Pill> : <Pill tone="bad">missing</Pill>}</td>
                </tr>
              ))}
            </tbody>
          </table>
          {plan.notes.map((note) => (
            <p key={note} className="metric-note">Note: {note}</p>
          ))}
        </Card>
      ) : null}

      {plan ? (
        <Card>
          <h2>{t("recovery.step3")}</h2>
          <div className="field">
            <label htmlFor="dest">{t("recovery.destination")}</label>
            <input id="dest" value={destination} onChange={(e) => setDestination(e.target.value)} placeholder="C:\\Users\\me\\recovered" />
          </div>
          <label style={{ display: "flex", gap: 8, alignItems: "center", marginTop: 12 }}>
            <input type="checkbox" checked={approved} onChange={(e) => setApproved(e.target.checked)} />
            {t("recovery.approval")}
          </label>
          <button className="btn primary" style={{ marginTop: 12 }} disabled={!canExecute} onClick={execute}>
            {t("recovery.execute")}
          </button>
          <p className="metric-note">Safe destination mode. Original files are not changed.</p>
        </Card>
      ) : null}

      {report ? (
        <Card>
          <h2>{t("recovery.result")}</h2>
          <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
            <Pill tone={report.status === "completed" ? "ok" : "bad"}>{report.status}</Pill>
            <Pill tone="neutral">{report.restored} restored</Pill>
            <Pill tone="neutral">{report.verified} verified</Pill>
            {report.failed > 0 ? <Pill tone="bad">{report.failed} failed</Pill> : null}
          </div>
          <table style={{ marginTop: 12 }}>
            <thead>
              <tr>
                <th>{t("common.resource")}</th>
                <th>Destination</th>
                <th>{t("common.status")}</th>
              </tr>
            </thead>
            <tbody>
              {report.steps.map((step, index) => (
                <tr key={index}>
                  <td className="mono">{step.resource}</td>
                  <td className="mono" style={{ wordBreak: "break-all" }}>{step.destination}</td>
                  <td>{step.ok ? <Pill tone="ok">{step.message}</Pill> : <Pill tone="bad">{step.message}</Pill>}</td>
                </tr>
              ))}
            </tbody>
          </table>
          {report.warnings.map((warning) => (
            <Alert key={warning} tone="warn">{warning}</Alert>
          ))}
        </Card>
      ) : (
        <Card>
          <EmptyState title={t("recovery.title")} body="A plan is built from the recorded history. Nothing is written until you approve it." />
        </Card>
      )}
    </>
  );
}
