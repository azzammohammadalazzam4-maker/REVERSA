import { useMemo, useState } from "react";
import type { EventKind } from "../lib/api";
import { api, shortHash } from "../lib/api";
import { useApi } from "../lib/hooks";
import { useI18n } from "../lib/i18n";
import type { Key } from "../lib/i18n";
import { Card, EmptyState, ErrorState, KindBadge, Loading, PageHeader } from "../components/ui";

const kinds: EventKind[] = [
  "created",
  "modified",
  "deleted",
  "renamed",
  "moved",
  "metadata-changed",
  "restored",
  "verified",
];

export function Activity({ initialQuery }: { initialQuery: string }) {
  const { t } = useI18n();
  const [kind, setKind] = useState<EventKind | "all">("all");
  const [query, setQuery] = useState(initialQuery);
  const events = useApi(() => api.events(500), []);

  const rows = useMemo(() => {
    const list = events.data?.events ?? [];
    const needle = query.trim().toLowerCase();
    return list
      .filter((e) => (kind === "all" ? true : e.kind === kind))
      .filter((e) =>
        needle === ""
          ? true
          : e.path.toLowerCase().includes(needle) ||
            e.resource.toLowerCase().includes(needle) ||
            e.id.toLowerCase().includes(needle),
      )
      .slice()
      .reverse();
  }, [events.data, kind, query]);

  return (
    <>
      <PageHeader
        title={t("activity.title")}
        sub={t("activity.sub")}
        actions={
          <button className="btn" onClick={events.reload}>
            {t("common.refresh")}
          </button>
        }
      />

      <div className="grid cols-2">
        <div className="field">
          <label htmlFor="kind">{t("activity.filter.kind")}</label>
          <select id="kind" value={kind} onChange={(e) => setKind(e.target.value as EventKind | "all")}>
            <option value="all">{t("common.all")}</option>
            {kinds.map((k) => (
              <option key={k} value={k}>
                {t(`kind.${k}` as Key)}
              </option>
            ))}
          </select>
        </div>
        <div className="field">
          <label htmlFor="q">{t("common.search")}</label>
          <input id="q" value={query} onChange={(e) => setQuery(e.target.value)} placeholder={t("activity.filter.resource")} />
        </div>
      </div>

      <Card>
        {events.loading ? (
          <Loading />
        ) : !events.data ? (
          <ErrorState message={events.error ?? ""} offline={events.offline} onRetry={events.reload} />
        ) : rows.length === 0 ? (
          <EmptyState title={t("activity.empty")} body={t("state.empty.body")} />
        ) : (
          <table>
            <thead>
              <tr>
                <th>{t("common.time")}</th>
                <th>ID</th>
                <th>{t("common.kind")}</th>
                <th>{t("common.path")}</th>
                <th>{t("common.hash")}</th>
                <th className="right">{t("common.confidence")}</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((event) => (
                <tr key={event.id}>
                  <td className="muted" style={{ whiteSpace: "nowrap" }}>
                    {event.at.replace("T", " ").replace("Z", "")}
                  </td>
                  <td className="mono">{event.id}</td>
                  <td><KindBadge kind={event.kind} /></td>
                  <td className="mono" style={{ wordBreak: "break-all" }}>{event.path}</td>
                  <td className="mono muted" title={event.hash ?? ""}>{shortHash(event.hash)}</td>
                  <td className="right">{event.confidence}%</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
        {events.data ? (
          <p className="metric-note" style={{ marginTop: 12 }}>
            {rows.length} event(s) shown.
          </p>
        ) : null}
      </Card>
    </>
  );
}
