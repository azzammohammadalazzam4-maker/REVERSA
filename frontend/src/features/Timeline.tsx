import { useMemo, useState } from "react";
import { api, shortHash } from "../lib/api";
import type { EventRow } from "../lib/api";
import { useApi } from "../lib/hooks";
import { useI18n } from "../lib/i18n";
import { Card, EmptyState, ErrorState, KindBadge, Loading, PageHeader, Pill } from "../components/ui";

function dayOf(iso: string): string {
  return iso.slice(0, 10);
}

export function Timeline({ onPlan }: { onPlan: (resource: string, event: string) => void }) {
  const { t } = useI18n();
  const events = useApi(() => api.events(500), []);
  const [selected, setSelected] = useState<EventRow | null>(null);

  const groups = useMemo(() => {
    const map = new Map<string, EventRow[]>();
    for (const event of events.data?.events ?? []) {
      const key = dayOf(event.at);
      const list = map.get(key) ?? [];
      list.push(event);
      map.set(key, list);
    }
    return [...map.entries()].sort((a, b) => (a[0] < b[0] ? 1 : -1));
  }, [events.data]);

  if (events.loading) return <Loading />;
  if (!events.data) {
    return <ErrorState message={events.error ?? ""} offline={events.offline} onRetry={events.reload} />;
  }

  return (
    <>
      <PageHeader title={t("timeline.title")} sub={t("timeline.sub")} />
      {groups.length === 0 ? (
        <Card>
          <EmptyState />
        </Card>
      ) : (
        <div className="split">
          <Card>
            {groups.map(([day, list]) => (
              <div key={day} style={{ marginBottom: 20 }}>
                <h2 style={{ marginBottom: 8 }}>{day}</h2>
                <div className="timeline-list">
                  {list.map((event) => (
                    <button
                      key={event.id}
                      className="timeline-item"
                      onClick={() => setSelected(event)}
                      style={{
                        background: selected?.id === event.id ? "var(--surface-2)" : "transparent",
                        border: "1px solid transparent",
                        borderRadius: 6,
                        cursor: "pointer",
                        textAlign: "start",
                        color: "inherit",
                        width: "100%",
                      }}
                    >
                      <span className="muted mono">{event.at.slice(11, 19)}</span>
                      <span className="timeline-rail">
                        <span className="timeline-node" />
                      </span>
                      <span style={{ display: "grid", gap: 4 }}>
                        <span style={{ display: "flex", gap: 8, alignItems: "center" }}>
                          <KindBadge kind={event.kind} />
                          <span className="mono" style={{ wordBreak: "break-all" }}>{event.path}</span>
                        </span>
                        <span className="metric-note">
                          {event.id} · {shortHash(event.hash)} · {event.reversibility}
                        </span>
                      </span>
                    </button>
                  ))}
                </div>
              </div>
            ))}
          </Card>

          <Card>
            <h2>{t("resources.details")}</h2>
            {!selected ? (
              <p className="muted">{t("timeline.select")}</p>
            ) : (
              <div style={{ display: "grid", gap: 8 }}>
                <div style={{ display: "flex", gap: 8 }}>
                  <KindBadge kind={selected.kind} />
                  <Pill tone={selected.reversibility === "reversible" ? "ok" : "warn"}>
                    {selected.reversibility}
                  </Pill>
                </div>
                <div className="metric-note">Event</div>
                <div className="mono">{selected.id}</div>
                <div className="metric-note">{t("common.path")}</div>
                <div className="mono" style={{ wordBreak: "break-all" }}>{selected.path}</div>
                <div className="metric-note">{t("common.hash")}</div>
                <div className="mono" style={{ wordBreak: "break-all" }}>{selected.hash ?? "—"}</div>
                <div className="metric-note">{t("common.time")}</div>
                <div>{selected.at}</div>
                {selected.kind !== "deleted" && selected.hash ? (
                  <button
                    className="btn primary"
                    style={{ marginTop: 8 }}
                    onClick={() => onPlan(selected.resource, selected.id)}
                  >
                    {t("overview.quick.plan")}
                  </button>
                ) : (
                  <p className="metric-note">This event has no stored content to restore.</p>
                )}
              </div>
            )}
          </Card>
        </div>
      )}
    </>
  );
}
