import { useState } from "react";
import { api, formatBytes } from "../lib/api";
import type { GcReport } from "../lib/api";
import { useApi } from "../lib/hooks";
import { useI18n } from "../lib/i18n";
import { Alert, Card, Dialog, ErrorState, Loading, Metric, PageHeader } from "../components/ui";

export function Storage() {
  const { t } = useI18n();
  const storage = useApi(() => api.storage(), []);
  const [preview, setPreview] = useState<GcReport | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [offline, setOffline] = useState(false);
  const [confirming, setConfirming] = useState(false);
  const [busy, setBusy] = useState(false);

  async function runGc(confirm: boolean) {
    setBusy(true);
    setError(null);
    const result = await api.gc(confirm);
    setBusy(false);
    setConfirming(false);
    if (!result.ok) {
      setError(result.error);
      setOffline(result.offline);
      return;
    }
    setPreview(result.data);
    if (confirm) storage.reload();
  }

  if (storage.loading) return <Loading />;
  if (!storage.data) {
    return <ErrorState message={storage.error ?? ""} offline={storage.offline} onRetry={storage.reload} />;
  }

  const s = storage.data;

  return (
    <>
      <PageHeader
        title={t("storage.title")}
        sub={t("storage.sub")}
        actions={<button className="btn" onClick={storage.reload}>{t("common.refresh")}</button>}
      />

      {offline ? <Alert tone="warn">{t("state.offline.body")}</Alert> : null}
      {error && !offline ? <Alert tone="bad">{error}</Alert> : null}

      <div className="grid cols-4">
        <Metric label={t("storage.used")} value={formatBytes(s.bytes)} note={s.path} />
        <Metric label={t("status.objects")} value={s.objects} />
        <Metric label={t("storage.referenced")} value={s.referenced_by_events} />
        <Metric label={t("storage.unreferenced")} value={s.unreferenced} />
      </div>

      <Card>
        <h2>{t("storage.gc")}</h2>
        <Alert tone="warn">{t("storage.warning")}</Alert>
        <div style={{ display: "flex", gap: 8, marginTop: 12 }}>
          <button className="btn" onClick={() => runGc(false)} disabled={busy}>
            {t("storage.gc.dry")}
          </button>
          <button
            className="btn danger"
            onClick={() => setConfirming(true)}
            disabled={busy || !preview || preview.candidates === 0}
          >
            {t("storage.gc.run")}
          </button>
        </div>

        {preview ? (
          <div style={{ marginTop: 16, display: "grid", gap: 6 }}>
            <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
              <span className="pill">{preview.dry_run ? "dry run" : "executed"}</span>
              <span className="pill">{preview.candidates} candidate(s)</span>
              <span className="pill">{formatBytes(preview.candidate_bytes)}</span>
              {preview.deleted > 0 ? <span className="pill">{preview.deleted} deleted</span> : null}
            </div>
            {preview.candidates_list.map((hash) => (
              <div key={hash} className="mono" style={{ wordBreak: "break-all" }}>{hash}</div>
            ))}
            {preview.notes.map((note) => (
              <p key={note} className="metric-note">{note}</p>
            ))}
          </div>
        ) : (
          <p className="metric-note" style={{ marginTop: 12 }}>
            No preview yet. A preview reports what cleanup would remove; it deletes nothing.
          </p>
        )}
      </Card>

      {confirming ? (
        <Dialog
          title={t("storage.gc.run")}
          onClose={() => setConfirming(false)}
          footer={
            <>
              <button className="btn" onClick={() => setConfirming(false)}>{t("common.cancel")}</button>
              <button className="btn danger" onClick={() => runGc(true)} disabled={busy}>
                {t("common.confirm")}
              </button>
            </>
          }
        >
          <p style={{ margin: 0 }}>
            This removes {preview?.candidates ?? 0} unreferenced object(s), about{" "}
            {formatBytes(preview?.candidate_bytes ?? 0)}. The action cannot be undone.
          </p>
          <p className="metric-note">
            Objects referenced by an event, a plan, or the journal are never candidates.
          </p>
        </Dialog>
      ) : null}
    </>
  );
}
