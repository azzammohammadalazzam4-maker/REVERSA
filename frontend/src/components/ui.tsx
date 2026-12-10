import { useEffect, useRef } from "react";
import type { ReactNode } from "react";
import { useI18n } from "../lib/i18n";
import type { Key } from "../lib/i18n";
import type { EventKind, Reversibility } from "../lib/api";

export function Card({ children, className }: { children: ReactNode; className?: string }) {
  return <section className={`card ${className ?? ""}`}>{children}</section>;
}

export function PageHeader({
  title,
  sub,
  actions,
}: {
  title: string;
  sub?: string;
  actions?: ReactNode;
}) {
  return (
    <header className="page-head">
      <div>
        <h1>{title}</h1>
        {sub ? <p className="sub">{sub}</p> : null}
      </div>
      {actions ? <div style={{ display: "flex", gap: 8 }}>{actions}</div> : null}
    </header>
  );
}

export function Metric({
  label,
  value,
  note,
}: {
  label: string;
  value: ReactNode;
  note?: string;
}) {
  return (
    <div className="card">
      <div className="metric-label">{label}</div>
      <div className="metric-value">{value}</div>
      {note ? <div className="metric-note">{note}</div> : null}
    </div>
  );
}

export function Pill({
  tone = "neutral",
  children,
  title,
}: {
  tone?: "neutral" | "ok" | "warn" | "bad" | "info";
  children: ReactNode;
  title?: string;
}) {
  const dotClass = tone === "ok" ? "ok" : tone === "warn" ? "warn" : tone === "bad" ? "bad" : "";
  return (
    <span className="pill" title={title}>
      <span className={`dot ${dotClass}`} aria-hidden="true" />
      {children}
    </span>
  );
}

export function KindBadge({ kind }: { kind: EventKind }) {
  const { t } = useI18n();
  return (
    <Pill tone={kind === "deleted" ? "bad" : kind === "restored" ? "ok" : "neutral"}>
      {t(`kind.${kind}` as Key)}
    </Pill>
  );
}

export function ReversibilityBadge({ value }: { value: Reversibility }) {
  const tone = value === "reversible" ? "ok" : value === "unknown" ? "warn" : "neutral";
  return <Pill tone={tone}>{value}</Pill>;
}

export function Loading() {
  const { t } = useI18n();
  return (
    <div className="state" role="status" aria-live="polite">
      <span className="dot warn" />
      <p>{t("common.loading")}</p>
    </div>
  );
}

export function EmptyState({ title, body }: { title?: string; body?: string }) {
  const { t } = useI18n();
  return (
    <div className="state">
      <h3>{title ?? t("state.empty.title")}</h3>
      <p style={{ margin: 0, maxWidth: 460 }}>{body ?? t("state.empty.body")}</p>
    </div>
  );
}

export function ErrorState({
  message,
  offline,
  onRetry,
}: {
  message: string;
  offline?: boolean;
  onRetry?: () => void;
}) {
  const { t } = useI18n();
  return (
    <div className="state">
      <h3>{offline ? t("state.offline.title") : t("state.error.title")}</h3>
      <p style={{ margin: 0, maxWidth: 560 }}>{offline ? t("state.offline.body") : message}</p>
      {!offline && onRetry ? (
        <button className="btn" onClick={onRetry}>
          {t("common.retry")}
        </button>
      ) : null}
      {offline ? (
        <pre className="code" style={{ textAlign: "start", maxWidth: 560 }}>
          {`cargo build --release\n./target/release/reversa.exe status\n\n# then start the desktop host\ncd frontend && npm run dev`}
        </pre>
      ) : null}
    </div>
  );
}

export function Dialog({
  title,
  children,
  onClose,
  footer,
}: {
  title: string;
  children: ReactNode;
  onClose: () => void;
  footer?: ReactNode;
}) {
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    document.addEventListener("keydown", onKey);
    ref.current?.focus();
    return () => document.removeEventListener("keydown", onKey);
  }, [onClose]);

  return (
    <div className="dialog-backdrop" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className="dialog" role="dialog" aria-modal="true" aria-label={title} tabIndex={-1} ref={ref}>
        <h2 style={{ margin: 0 }}>{title}</h2>
        {children}
        {footer ? <div style={{ display: "flex", justifyContent: "flex-end", gap: 8 }}>{footer}</div> : null}
      </div>
    </div>
  );
}

export function Toast({ message, tone = "info" }: { message: string; tone?: "info" | "bad" }) {
  return (
    <div className="toast" role="status" style={{ borderInlineStartColor: tone === "bad" ? "var(--danger)" : undefined }}>
      {message}
    </div>
  );
}

export function Field({
  label,
  children,
  hint,
}: {
  label: string;
  children: ReactNode;
  hint?: string;
}) {
  return (
    <div className="field">
      <label>{label}</label>
      {children}
      {hint ? <span className="metric-note">{hint}</span> : null}
    </div>
  );
}

export function Alert({ tone = "info", children }: { tone?: "info" | "warn" | "bad"; children: ReactNode }) {
  return <div className={`alert ${tone === "bad" ? "bad" : tone === "warn" ? "" : "info"}`}>{children}</div>;
}
