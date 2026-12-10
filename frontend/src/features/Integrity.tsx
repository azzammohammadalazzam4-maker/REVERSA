import { useState } from "react";
import { api, formatBytes } from "../lib/api";
import type { VerifyReport } from "../lib/api";
import { useI18n } from "../lib/i18n";
import { Alert, Card, EmptyState, Metric, PageHeader, Pill } from "../components/ui";

export function Integrity() {
  const { t } = useI18n();
  const [report, setReport] = useState<VerifyReport | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [offline, setOffline] = useState(false);
  const [busy, setBusy] = useState(false);

  async function run() {
    setBusy(true);
    setError(null);
    const result = await api.verify();
    setBusy(false);
    if (!result.ok) {
      setError(result.error);
      setOffline(result.offline);
      return;
    }
    setReport(result.data);
  }

  return (
    <>
      <PageHeader
        title={t("integrity.title")}
        sub={t("integrity.sub")}
        actions={
          <button className="btn primary" onClick={run} disabled={busy}>
            {busy ? t("common.loading") : t("integrity.run")}
          </button>
        }
      />

      {offline ? <Alert tone="warn">{t("state.offline.body")}</Alert> : null}
      {error && !offline ? <Alert tone="bad">{error}</Alert> : null}

      {!report ? (
        <Card>
          <EmptyState
            title={t("integrity.title")}
            body="Verification re-hashes every stored object and compares it with its name. Run it to get a real result."
          />
        </Card>
      ) : (
        <>
          <div className="grid cols-4">
            <Metric label={t("integrity.checked")} value={report.checked} />
            <Metric label={t("integrity.valid")} value={report.valid} />
            <Metric label={t("integrity.corrupted")} value={report.corrupted.length} />
            <Metric label={t("integrity.duration")} value={`${report.duration_ms} ms`} note={formatBytes(report.bytes)} />
          </div>

          <Card>
            <div style={{ display: "flex", gap: 8, alignItems: "center", marginBottom: 12 }}>
              <Pill tone={report.status === "ok" ? "ok" : "bad"}>{report.status}</Pill>
              <span className="muted">
                {report.missing.length} {t("integrity.missing").toLowerCase()}, {report.corrupted.length}{" "}
                {t("integrity.corrupted").toLowerCase()}
              </span>
            </div>
            {report.status === "ok" ? (
              <p className="muted">Every stored object matched its hash during this run.</p>
            ) : (
              <div style={{ display: "grid", gap: 6 }}>
                {report.missing.map((hash) => (
                  <div key={hash} className="mono">missing: {hash}</div>
                ))}
                {report.corrupted.map((hash) => (
                  <div key={hash} className="mono">corrupted: {hash}</div>
                ))}
              </div>
            )}
          </Card>
        </>
      )}
    </>
  );
}
