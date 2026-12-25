import type { IconName } from "../design/icons";
import type { Screen } from "../store";

// Five places, each with a few screens shown as tabs. Labels are English,
// translated where shown (i18n.test.ts reads this file).

export type Place = "home" | "find" | "apply" | "data" | "settings";

export const PLACES: { id: Place; label: string; key: string; icon: IconName; screens: Screen[] }[] = [
  { id: "home", label: "Today", key: "1", icon: "home", screens: ["today", "monitor", "health"] },
  { id: "find", label: "Find", key: "2", icon: "search", screens: ["companies", "jobs", "market"] },
  { id: "apply", label: "Apply", key: "3", icon: "send", screens: ["outreach", "tailor"] },
  { id: "data", label: "Sources", key: "4", icon: "connections", screens: ["sources", "builder", "dataio"] },
  { id: "settings", label: "Settings", key: "5", icon: "settings", screens: ["settings", "compliance", "usage"] },
];

export const NAV: { id: Screen; label: string; icon: IconName }[] = [
  { id: "today", label: "Overview", icon: "home" },
  { id: "monitor", label: "Live activity", icon: "activity" },
  { id: "health", label: "Health", icon: "check" },
  { id: "companies", label: "Companies and map", icon: "company" },
  { id: "jobs", label: "Job offers", icon: "work" },
  { id: "market", label: "Tenders and news", icon: "news" },
  { id: "outreach", label: "Applications", icon: "send" },
  { id: "tailor", label: "CV and letter", icon: "doc" },
  { id: "sources", label: "Source manager", icon: "connections" },
  { id: "builder", label: "Scraper builder", icon: "builder" },
  { id: "dataio", label: "Import and export", icon: "files" },
  { id: "settings", label: "Profile, AI and email", icon: "settings" },
  { id: "compliance", label: "Compliance center", icon: "shield" },
  { id: "usage", label: "AI usage", icon: "usage" },
];

export const placeOf = (s: Screen): Place => PLACES.find((p) => p.screens.includes(s))?.id ?? "home";
export const navLabel = (s: Screen) => NAV.find((n) => n.id === s)?.label ?? s;
