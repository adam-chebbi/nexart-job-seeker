// Interface language: English and French.
//
// Every visible string is written in English inside t("…") and looked up in
// the French dictionary. A test (i18n.test.ts) fails the build if a t()
// string has no French entry, so no screen is half translated.

import { fr } from "./fr";

export type Lang = "en" | "fr";
const KEY = "nexart-js:lang";

function initial(): Lang {
  try {
    const saved = localStorage.getItem(KEY);
    if (saved === "en" || saved === "fr") return saved;
  } catch {
    /* storage blocked */
  }
  return typeof navigator !== "undefined" && navigator.language?.toLowerCase().startsWith("fr") ? "fr" : "en";
}

let current: Lang = typeof window === "undefined" ? "en" : initial();

export function getLang(): Lang {
  return current;
}

export function applyLang(lang: Lang) {
  current = lang;
  try {
    localStorage.setItem(KEY, lang);
  } catch {
    /* not remembered, still applied */
  }
  if (typeof document !== "undefined") document.documentElement.lang = lang;
}

/** Translate an English interface string. `{name}` placeholders are filled from `vars`. */
export function t(text: string, vars?: Record<string, string | number>): string {
  const base = current === "fr" ? (fr[text] ?? text) : text;
  return vars ? base.replace(/\{(\w+)\}/g, (m, k: string) => (k in vars ? String(vars[k]) : m)) : base;
}

/** Plural helper: t(one) for 1, t(many) otherwise, with {n}. */
export function tn(n: number, one: string, many: string, vars: Record<string, string | number> = {}): string {
  return t(n === 1 ? one : many, { n: n.toLocaleString(locale()), ...vars });
}

export function locale(): string {
  return current === "fr" ? "fr-FR" : "en-GB";
}

/** Dates and numbers in the interface language. */
export function fmtDate(ms: number, opts: Intl.DateTimeFormatOptions = { dateStyle: "medium" }): string {
  return new Date(ms).toLocaleString(locale(), opts);
}
