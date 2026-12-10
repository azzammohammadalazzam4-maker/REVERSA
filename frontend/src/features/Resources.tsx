import { useState } from "react";
import { api, shortHash } from "../lib/api";
import type { ResourceRow } from "../lib/api";
import { useApi } from "../lib/hooks";
import { useI18n } from "../lib/i18n";
import { Card, EmptyState, ErrorState, Loading, PageHeader, Pill } from "../components/ui";

export function Resources({ onPlan }: { onPlan: (resource: string, event: string) => void }) {
  const { t } = useI18n();
  const list = useApi(() => api.resources(), []);
  const [selected, setSelected] = useState<ResourceRow | null>(null);
  const versions = useApi(
    () => (selected ? api.inspectResource(selected.resource) : Promise.resolve({ ok: true as const, data: { resource: "", versions: [] } })),
    [selected?.resource],
  );

  return (
    <>
      <PageHeader
        title={t("resources.title")}
        sub={t("resources.sub")}
        actions={<button className="btn" onClick={list.reload}>{t("common.refresh")}</button>}
      />
      <div className="split">
        <Card>
          {list.loading ? (
            <Loading />
          ) : !list.data ? (
            <ErrorState message={list.error ?? ""} offline={list.offline} onRetry={list.reload} />
          ) : list.data.resources.length === 0 ? (
            <EmptyState />
          ) : (
            <table>
              <thead>
                <tr>
                  <th>{t("common.status")}</th>
                  <th>{t("common.path")}</th>
                  <th>{t("common.versions")}</th>
                  <th>{t("common.hash")}</th>
                  <th>{t("common.time")}</th>
                </tr>
              </thead>
              <tbody>
                {list.data.resources.map((row) => (
                  <tr
                    key={row.resource}
                    onClick={() => setSelected(row)}
                    style={{ cursor: "pointer", background: selected?.resource === row.resource ? "var(--surface-2)" : undefined }}
                  >
                    <td>
                      <Pill tone={row.deleted ? "bad" : "ok"}>
                        {row.deleted ? t("resources.deleted") : t("resources.present")}
                      </Pill>
                    </td>
                    <td className="mono" style={{ wordBreak: "break-all" }}>{row.path}</td>
                    <td>{row.versions}</td>
                    <td className="mono muted">{shortHash(row.current_hash)}</td>
                    <td className="muted" style={{ whiteSpace: "nowrap" }}>{row.last_at.replace("T", " ").replace("Z", "")}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </Card>

        <Card>
          <h2>{t("resources.details")}</h2>
          {!selected ? (
            <p className="muted">Select a resource to see its stored versions.</p>
          ) : versions.loading ? (
            <Loading />
          ) : !versions.data ? (
            <ErrorState message={versions.error ?? ""} offline={versions.offline} onRetry={versions.reload} />
          ) : versions.data.versions.length === 0 ? (
            <p className="muted">{t("resources.noVersions")}</p>
          ) : (
            <div style={{ display: "grid", gap: 10 }}>
              <div className="mono" style={{ wordBreak: "break-all" }}>{selected.path}</div>
              {versions.data.versions.map((version) => (
                <div key={version.event} style={{ borderTop: "1px solid var(--border)", paddingTop: 8 }}>
                  <div style={{ display: "flex", justifyContent: "space-between", gap: 8 }}>
                    <span>{version.at.replace("T", " ").replace("Z", "")}</span>
                    <Pill tone={version.stored ? "ok" : "bad"}>
                      {version.stored ? "stored" : "missing"}
                    </Pill>
                  </div>
                  <div className="mono muted" style={{ fontSize: 11.5, wordBreak: "break-all" }}>{version.hash}</div>
                  <button
                    className="btn primary"
                    style={{ marginTop: 6 }}
                    disabled={!version.stored}
                    onClick={() => onPlan(selected.resource, version.event)}
                  >
                    {t("recovery.plan")}
                  </button>
                </div>
              ))}
            </div>
          )}
        </Card>
      </div>
    </>
  );
}
