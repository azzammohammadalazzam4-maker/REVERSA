export type Route =
  | "overview"
  | "activity"
  | "timeline"
  | "resources"
  | "recovery"
  | "integrity"
  | "storage"
  | "settings";

export const routes: { id: Route; labelKey: string; icon: string }[] = [
  { id: "overview", labelKey: "nav.overview", icon: "◎" },
  { id: "activity", labelKey: "nav.activity", icon: "≡" },
  { id: "timeline", labelKey: "nav.timeline", icon: "⌁" },
  { id: "resources", labelKey: "nav.resources", icon: "▤" },
  { id: "recovery", labelKey: "nav.recovery", icon: "↺" },
  { id: "integrity", labelKey: "nav.integrity", icon: "✓" },
  { id: "storage", labelKey: "nav.storage", icon: "▦" },
  { id: "settings", labelKey: "nav.settings", icon: "⚙" },
];
