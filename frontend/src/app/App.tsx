import { useCallback, useMemo, useState } from "react";
import type { FormEvent } from "react";
import { Activity } from "../features/Activity";
import { Integrity } from "../features/Integrity";
import { Onboarding } from "../features/Onboarding";
import { Overview } from "../features/Overview";
import { Recovery } from "../features/Recovery";
import { Resources } from "../features/Resources";
import { Settings } from "../features/Settings";
import { Storage } from "../features/Storage";
import { Timeline } from "../features/Timeline";
import { engineAvailable } from "../lib/api";
import { useI18n } from "../lib/i18n";
import type { Key } from "../lib/i18n";
import { routes } from "./routes";
import type { Route } from "./routes";

const titleKeys: Record<Route, Key> = {
  overview: "nav.overview",
  activity: "nav.activity",
  timeline: "nav.timeline",
  resources: "nav.resources",
  recovery: "nav.recovery",
  integrity: "nav.integrity",
  storage: "nav.storage",
  settings: "nav.settings",
};

export function App() {
  const { t } = useI18n();
  const [onboarded, setOnboarded] = useState(() => localStorage.getItem("reversa.onboarded") === "1");
  const [route, setRoute] = useState<Route>("overview");
  const [collapsed, setCollapsed] = useState(false);
  const [query, setQuery] = useState("");
  const [preset, setPreset] = useState<{ resource: string; event: string } | null>(null);

  const go = useCallback((next: Route) => setRoute(next), []);

  const openPlan = useCallback((resource: string, event: string) => {
    setPreset({ resource, event });
    setRoute("recovery");
  }, []);

  const online = useMemo(() => engineAvailable(), []);

  function onSearch(event: FormEvent) {
    event.preventDefault();
    if (query.trim() !== "") setRoute("activity");
  }

  if (!onboarded) {
    return <Onboarding onDone={() => setOnboarded(true)} />;
  }

  return (
    <div className="app" data-collapsed={collapsed}>
      <aside className="sidebar" aria-label="Main">
        <div className="brand">
          <span className="brand-mark" aria-hidden="true" />
          <span className="brand-name">{t("app.name")}</span>
        </div>
        <nav style={{ display: "grid", gap: 2 }}>
          {routes.map((item) => (
            <button
              key={item.id}
              className="nav-item"
              aria-current={route === item.id ? "page" : undefined}
              onClick={() => go(item.id)}
              title={t(item.labelKey as Key)}
            >
              <span className="nav-icon" aria-hidden="true">{item.icon}</span>
              <span className="nav-label">{t(item.labelKey as Key)}</span>
            </button>
          ))}
        </nav>
        <div className="sidebar-footer">
          <div style={{ display: "flex", gap: 6, alignItems: "center" }}>
            <span className={`dot ${online ? "ok" : "warn"}`} aria-hidden="true" />
            <span>{online ? "engine connected" : "engine not connected"}</span>
          </div>
          <span>REVERSA 0.1.0</span>
          <button className="btn ghost" onClick={() => setCollapsed(!collapsed)} title={t("nav.collapse")}>
            {collapsed ? "»" : "«"}
          </button>
        </div>
      </aside>

      <div className="main">
        <header className="topbar">
          <strong style={{ fontWeight: 600 }}>{t(titleKeys[route])}</strong>
          <form className="search" onSubmit={onSearch} role="search">
            <span aria-hidden="true" className="muted">⌕</span>
            <input
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder={t("topbar.search")}
              aria-label={t("topbar.search")}
            />
            <span className="kbd">Enter</span>
          </form>
          <a className="btn ghost" href="../README.md" target="_blank" rel="noreferrer">
            {t("nav.help")}
          </a>
        </header>

        <main className="content">
          {route === "overview" ? <Overview go={go} /> : null}
          {route === "activity" ? <Activity initialQuery={query} /> : null}
          {route === "timeline" ? <Timeline onPlan={openPlan} /> : null}
          {route === "resources" ? <Resources onPlan={openPlan} /> : null}
          {route === "recovery" ? <Recovery preset={preset} /> : null}
          {route === "integrity" ? <Integrity /> : null}
          {route === "storage" ? <Storage /> : null}
          {route === "settings" ? <Settings /> : null}
        </main>
      </div>
    </div>
  );
}
