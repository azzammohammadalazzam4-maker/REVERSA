import { api, formatBytes } from "../lib/api";
import type { Route } from "../app/routes";
import { useApi } from "../lib/hooks";
import { useI18n } from "../lib/i18n";
import {
  Card,
  EmptyState,
  ErrorState,
  KindBadge,
  Loading,
  Metric,
  PageHeader,
  Pill,
} from "../components/ui";

export function Overview({ go }: { go: (route: Route) => void }) {
  const { t } = useI18n();
  const status = useApi(() => api.status(), []);
  const events = useApi(() => api.events(6), []);
  const storage = useApi(() => api.storage(), []);

  if (status.loading) return <Loading />;
  if (!status.data) {
    return (
      <ErrorState
        message={status.error ?? "No status"}
        offline={status.offline}
        onRetry={status.reload}
      />
    );
  }

  const s = status.data;
  const monitoringTone = s.monitoring === "armed" ? "ok" : s.monitoring === "stopped" ? "warn" : "neutral";
  const storageUsed = storage.data?.bytes ?? 0;

  return (
    <>
      <PageHeader
        title={t("overview.title")}
        sub={t("overview.sub")}
        actions={
          <button className="btn" onClick={() => { status.reload(); events.reload(); storage.reload(); }}>
            {t("common.refresh")}
          </button>
        }
      />

      <div className="grid cols-4">
        <Metric
          label={t("status.monitoring")}
          value={<Pill tone={monitoringTone}>{s.monitoring}</Pill>}
          note={`${s.watched_roots} ${t("status.monitored").toLowerCase()}`}
        />
        <Metric label={t("status.events")} value={s.events} note={s.last_event_at || t("common.none")} />
        <Metric label={t("status.objects")} value={s.objects} note={formatBytes(storageUsed)} />
        <Metric label={t("overview.indexing")} value={<Pill tone="neutral">{s.monitoring === "armed" ? "ready" : "idle"}</Pill>} note={s.home} />
      </div>

      {s.warnings.length > 0 ? (
        <div className="alert">
          {s.warnings.slice(0, 3).map((w) => (
            <div key={w}>{w}</div>
          ))}
        </div>
      ) : null}

      <div className="split">
        <Card>
          <h2>{t("overview.recent")}</h2>
          {events.loading ? (
            <Loading />
          ) : !events.data ? (
            <ErrorState message={events.error ?? ""} offline={events.offline} onRetry={events.reload} />
          ) : events.data.events.length === 0 ? (
            <EmptyState />
          ) : (
            <table>
              <thead>
                <tr>
                  <th>{t("common.kind")}</th>
                  <th>{t("common.path")}</th>
                  <th>{t("common.time")}</th>
                  <th>{t("common.reversibility")}</th>
                </tr>
              </thead>
              <tbody>
                {[...events.data.events].reverse().map((event) => (
                  <tr key={event.id}>
                    <td><KindBadge kind={event.kind} /></td>
                    <td className="mono" title={event.path}>{event.path}</td>
                    <td className="muted">{event.at.replace("T", " ").replace("Z", "")}</td>
                    <td>{event.reversibility}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </Card>

        <div className="grid" style={{ gap: 16 }}>
          <Card>
            <h2>{t("overview.quick")}</h2>
            <div style={{ display: "grid", gap: 8 }}>
              <button className="btn" onClick={() => go("timeline")}>{t("overview.quick.timeline")}</button>
              <button className="btn" onClick={() => go("activity")}>{t("overview.quick.inspect")}</button>
              <button className="btn" onClick={() => go("recovery")}>{t("overview.quick.plan")}</button>
              <button className="btn" onClick={() => go("integrity")}>{t("overview.quick.verify")}</button>
            </div>
          </Card>
          <Card>
            <h2>{t("overview.health")}</h2>
            <div style={{ display: "grid", gap: 8 }}>
              <div style={{ display: "flex", justifyContent: "space-between" }}>
                <span className="muted">{t("integrity.missing")}</span>
                <span>{storage.data?.unreferenced ?? 0}</span>
              </div>
              <div style={{ display: "flex", justifyContent: "space-between" }}>
                <span className="muted">{t("resources.deleted")}</span>
                <span>{s.resources}</span>
              </div>
              <div className="bar" aria-hidden="true">
                <span style={{ width: `${Math.min(100, s.objects === 0 ? 0 : 100)}%` }} />
              </div>
              <span className="metric-note">
                {s.objects === 0 ? "No stored versions yet." : `${s.objects} object(s) available for recovery.`}
              </span>
            </div>
          </Card>
        </div>
      </div>
    </>
  );
}
