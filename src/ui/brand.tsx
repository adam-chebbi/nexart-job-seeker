// Logo and theme. The SVGs are imported straight from /brand (see the
// @brand alias in vite.config.ts), so updating a brand file updates the app.

import { useEffect, useState } from "react";
import markDark from "@brand/mark-dark.svg";
import markLight from "@brand/mark-light.svg";
import wordmarkDark from "@brand/wordmark-dark.svg";
import wordmarkLight from "@brand/wordmark-light.svg";

export const PRODUCT_NAME = "Nexart Job Seeker";

export type Theme = "dark" | "light";
const THEME_KEY = "nexart-js:theme";
const listeners = new Set<(t: Theme) => void>();

function initialTheme(): Theme {
  try {
    const saved = localStorage.getItem(THEME_KEY);
    if (saved === "dark" || saved === "light") return saved;
  } catch {
    /* storage blocked */
  }
  return window.matchMedia?.("(prefers-color-scheme: light)").matches ? "light" : "dark";
}

let current: Theme = initialTheme();
document.documentElement.dataset.theme = current;

export function setTheme(t: Theme) {
  current = t;
  document.documentElement.dataset.theme = t;
  try {
    localStorage.setItem(THEME_KEY, t);
  } catch {
    /* not remembered, still applied */
  }
  listeners.forEach((fn) => fn(t));
}

export function useTheme(): Theme {
  const [t, setT] = useState(current);
  useEffect(() => {
    listeners.add(setT);
    return () => void listeners.delete(setT);
  }, []);
  return t;
}

/**
 * The "dark" files carry their own night-blue background, which matches the
 * dark theme's --bg exactly, so they sit seamlessly on it.
 */
export function Wordmark({ height = 22 }: { height?: number }) {
  const theme = useTheme();
  // wordmark-dark.svg has 20 units of padding top and bottom (viewBox 108 tall
  // vs 68 for the light file), so it is drawn taller to match the glyph size.
  return theme === "dark" ? (
    <img src={wordmarkDark} alt={PRODUCT_NAME} style={{ height: height * (108 / 68), margin: `${-height * (20 / 68)}px ${-height * (24 / 68)}px` }} />
  ) : (
    <img src={wordmarkLight} alt={PRODUCT_NAME} style={{ height }} />
  );
}

export function Mark({ size = 32 }: { size?: number }) {
  const theme = useTheme();
  return <img src={theme === "dark" ? markDark : markLight} alt="" width={size} height={size} />;
}
