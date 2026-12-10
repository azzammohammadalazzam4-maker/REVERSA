import { useEffect, useState } from "react";
import { api, formatBytes } from "../lib/api";
import type { Config, DoctorReport, Watch } from "../lib/api";
import { useApi } from "../lib/hooks";
import { useI18n } from "../lib/i18n";
import { Alert, Card, ErrorState, Field, Loading, PageHeader, Pill, Toast } from "../components/ui";

export function Settings() {
  const { t, lang, setLang } = useI18n();
  const config = useApi(() => api.config(), []);
  const watches = useApi(() => api.watches(), []);
  const [form, setForm] = useState<Config | null>(null);
  const [newPath, setNewPath] = useState("");
  const [toast, setToast] = useState<string | null>(null);
  const [doctor, setDoctor] = useState<DoctorReport | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [offline, setOffline] = useState(false);
  const [theme, setTheme] = useState<string>(
    document.documentElement.dataset.theme === "light" ? "light" : "dark",
  );

  useEffect(() => {
    if (config.data) setForm(config.data);
  }, [config.data]);

  async function save(key: string, value: string) {
    const result = await api.setConfig(key, value);
    if (!result.ok) {
      setError(result.error);
      setOffline(result.offline);
      return;
    }
    setToast(result.data.message);
    setError(null);
    config.reload();
  }

  async function addWatch() {
    const result = await api.addWatch(newPath);
    if (!result.ok) {
      setError(result.error);
      setOffline(result.offline);
      return;
    }
    setNewPath("");
    setToast(`watching ${result.data.path}`);
    watches.reload();
  }

  async function removeWatch(id: string) {
    const result = await api.removeWatch(id);
    if (!result.ok) {
      setError(result.error);
      setOffline(result.offline);
      return;
    }
    setToast(`stopped watching ${id}`);
    watches.reload();
  }

  function applyTheme(next: string) {
    setTheme(next);
    document.documentElement.dataset.theme = next;
  }

  if (config.loading) return <Loading />;
  if (!config.data || !form) {
    return <ErrorState message={config.error ?? ""} offline={config.offline} onRetry={config.reload} />;
  }

  const list: Watch[] = watches.data?.watches ?? [];

  return (
    <>
      <PageHeader title={t("settings.title")} sub={t("settings.sub")} />

      {offline ? <Alert tone="warn">{t("state.offline.body")}</Alert> : null}
      {error && !offline ? <Alert tone="bad">{error}</Alert> : null}

      <div className="grid cols-2">
        <Card>
          <h2>{t("settings.general")}</h2>
          <div className="grid" style={{ gap: 12 }}>
            <Field label={t("settings.language")}>
              <select
                value={lang}
                onChange={(e) => {
                  const next = e.target.value === "ar" ? "ar" : "en";
                  setLang(next);
                  void save("language", next);
                }}
              >
                <option value="en">English</option>
                <option value="ar">العربية</option>
              </select>
            </Field>
            <Field label={t("settings.theme")}>
              <select value={theme} onChange={(e) => applyTheme(e.target.value)}>
                <option value="dark">Dark</option>
                <option value="light">Light</option>
              </select>
            </Field>
            <Field label={t("settings.interval")}>
              <input
                type="number"
                min={100}
                value={form.interval_ms}
                onChange={(e) => setForm({ ...form, interval_ms: Number(e.target.value) })}
              />
            </Field>
            <button className="btn" onClick={() => save("interval-ms", String(form.interval_ms))}>
              {t("settings.save")}
            </button>
          </div>
        </Card>

        <Card>
          <h2>{t("settings.storage")}</h2>
          <div className="grid" style={{ gap: 12 }}>
            <Field label={t("settings.quota")} hint={`${formatBytes(form.quota_bytes)}`}>
              <input
                type="number"
                min={0}
                value={form.quota_bytes}
                onChange={(e) => setForm({ ...form, quota_bytes: Number(e.target.value) })}
              />
            </Field>
            <Field label={t("settings.retention")} hint="0 keeps every version">
              <input
                type="number"
                min={0}
                value={form.retention_days}
                onChange={(e) => setForm({ ...form, retention_days: Number(e.target.value) })}
              />
            </Field>
            <div style={{ display: "flex", gap: 8 }}>
              <button className="btn" onClick={() => save("quota-bytes", String(form.quota_bytes))}>
                {t("settings.save")}
              </button>
              <button className="btn" onClick={() => save("retention-days", String(form.retention_days))}>
                {t("settings.save")}
              </button>
            </div>
          </div>
        </Card>

        <Card>
          <h2>{t("settings.monitoring")}</h2>
          <div style={{ display: "grid", gap: 8 }}>
            {list.length === 0 ? (
              <p className="muted">No watched locations yet.</p>
            ) : (
              list.map((watch) => (
                <div key={watch.id} style={{ display: "flex", gap: 8, alignItems: "center", justifyContent: "space-between" }}>
                  <span className="mono" style={{ wordBreak: "break-all" }}>{watch.path}</span>
                  <button className="btn ghost" onClick={() => removeWatch(watch.id)}>
                    {t("common.close")}
                  </button>
                </div>
              ))
            )}
            <Field label={t("settings.addWatch")}>
              <input value={newPath} onChange={(e) => setNewPath(e.target.value)} placeholder="C:\\Users\\me\\notes" />
            </Field>
            <button className="btn" onClick={addWatch} disabled={newPath.trim() === ""}>
              {t("settings.addWatch")}
            </button>
          </div>
        </Card>

        <Card>
          <h2>{t("settings.privacy")}</h2>
          <p className="muted" style={{ marginTop: 0 }}>{t("settings.localOnly")}</p>
          <Alert tone="warn">{t("settings.encryption")}</Alert>
          <div style={{ marginTop: 12, display: "flex", gap: 8 }}>
            <button
              className="btn"
              onClick={async () => {
                const result = await api.doctor();
                if (!result.ok) {
                  setError(result.error);
                  setOffline(result.offline);
                  return;
                }
                setDoctor(result.data);
              }}
            >
              {t("settings.doctor")}
            </button>
            <Pill tone="neutral">v0.1.0</Pill>
          </div>
          {doctor ? (
            <div style={{ marginTop: 12, display: "grid", gap: 4 }}>
              <Pill tone={doctor.status === "ok" ? "ok" : "warn"}>{doctor.status}</Pill>
              {doctor.checks.map((check) => (
                <div key={check.check} style={{ display: "flex", justifyContent: "space-between", gap: 8 }}>
                  <span className="muted">{check.check}</span>
                  <span className="mono">{check.result}</span>
                </div>
              ))}
              {doctor.problems.map((problem) => (
                <div key={problem} className="metric-note">{problem}</div>
              ))}
            </div>
          ) : null}
        </Card>
      </div>

      {toast ? <Toast message={toast} /> : null}
    </>
  );
}
