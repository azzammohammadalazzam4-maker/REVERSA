import { useState } from "react";
import { api } from "../lib/api";
import { useI18n } from "../lib/i18n";
import { Field } from "../components/ui";

export function Onboarding({ onDone }: { onDone: () => void }) {
  const { t } = useI18n();
  const [step, setStep] = useState(0);
  const [folder, setFolder] = useState("");
  const [added, setAdded] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [interval, setIntervalMs] = useState(1000);
  const [quota, setQuota] = useState(0);

  const steps = [
    {
      title: t("onboarding.welcome"),
      body: t("onboarding.body"),
      headline: t("onboarding.headline"),
    },
    { title: t("onboarding.locations"), body: t("onboarding.locations.body") },
    { title: t("onboarding.protection"), body: "" },
    { title: t("onboarding.privacy"), body: t("onboarding.privacy.body") },
    { title: t("onboarding.finish"), body: t("onboarding.done") },
  ];

  const current = steps[step];

  async function addFolder() {
    setError(null);
    const result = await api.addWatch(folder);
    if (!result.ok) {
      setError(result.error);
      return;
    }
    setAdded(result.data.path);
  }

  async function finish() {
    if (added) {
      await api.setConfig("interval-ms", String(interval));
      if (quota > 0) await api.setConfig("quota-bytes", String(quota));
    }
    localStorage.setItem("reversa.onboarded", "1");
    onDone();
  }

  return (
    <div style={{ display: "grid", placeItems: "center", minHeight: "100%", padding: 32 }}>
      <div className="card" style={{ maxWidth: 620, width: "100%", padding: 32, display: "grid", gap: 16 }}>
        <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
          <span className="brand-mark" aria-hidden="true" />
          <span className="brand-name">{t("app.name")}</span>
          <span className="metric-note" style={{ marginInlineStart: "auto" }}>
            {step + 1} / {steps.length}
          </span>
        </div>
        {current.headline ? <h1 style={{ fontSize: 26 }}>{current.headline}</h1> : null}
        <h2 style={{ margin: 0 }}>{current.title}</h2>
        {current.body ? <p className="muted" style={{ margin: 0 }}>{current.body}</p> : null}

        {step === 1 ? (
          <div style={{ display: "grid", gap: 8 }}>
            <Field label={t("settings.addWatch")} hint="The folder is read, never modified.">
              <input value={folder} onChange={(e) => setFolder(e.target.value)} placeholder="C:\\Users\\me\\notes" />
            </Field>
            <button className="btn" onClick={addFolder} disabled={folder.trim() === ""}>
              {t("settings.addWatch")}
            </button>
            {added ? <p className="metric-note">Added: {added}</p> : null}
            {error ? <p className="metric-note" style={{ color: "var(--danger)" }}>{error}</p> : null}
          </div>
        ) : null}

        {step === 2 ? (
          <div className="grid cols-2">
            <Field label={t("settings.interval")}>
              <input type="number" min={100} value={interval} onChange={(e) => setIntervalMs(Number(e.target.value))} />
            </Field>
            <Field label={t("settings.quota")} hint="0 means no limit is enforced">
              <input type="number" min={0} value={quota} onChange={(e) => setQuota(Number(e.target.value))} />
            </Field>
          </div>
        ) : null}

        {step === 3 ? (
          <ul className="muted" style={{ margin: 0, paddingInlineStart: 20 }}>
            <li>Paths, timestamps, hashes and content versions stay in the REVERSA home.</li>
            <li>No telemetry. No network access in the engine.</li>
            <li>Encryption at rest is not implemented yet.</li>
          </ul>
        ) : null}

        <div style={{ display: "flex", gap: 8, justifyContent: "flex-end" }}>
          <button className="btn ghost" onClick={onDone}>{t("onboarding.skip")}</button>
          {step > 0 ? <button className="btn" onClick={() => setStep(step - 1)}>{t("onboarding.back")}</button> : null}
          {step < steps.length - 1 ? (
            <button className="btn primary" onClick={() => setStep(step + 1)}>{t("onboarding.next")}</button>
          ) : (
            <button className="btn primary" onClick={finish}>{t("onboarding.finish")}</button>
          )}
        </div>
      </div>
    </div>
  );
}
