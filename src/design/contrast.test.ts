/// <reference types="node" />
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

// The design system promises WCAG AA (4.5:1) for text. This reads the real
// tokens from the CSS, so a color change that breaks contrast fails here.

const css = readFileSync(fileURLToPath(new URL("./tokens.css", import.meta.url)), "utf8");

function block(selector: string): Record<string, string> {
  const out: Record<string, string> = {};
  const re = new RegExp(`${selector.replace(/[[\]"()]/g, "\\$&")}\\s*\\{([^}]*)\\}`, "g");
  let m: RegExpExecArray | null;
  while ((m = re.exec(css))) for (const [, k, v] of m[1].matchAll(/(--[\w-]+):\s*([^;]+);/g)) out[k] = v.trim();
  return out;
}

const dark = block(":root");
const light = { ...dark, ...block(':root[data-theme="light"]') };

function hex(tokens: Record<string, string>, name: string): string {
  let v = tokens[name];
  for (let i = 0; i < 5 && v?.startsWith("var("); i++) v = tokens[v.slice(4, -1)];
  if (!v || !/^#[0-9a-f]{6}$/i.test(v)) throw new Error(`${name} is not a plain color: ${v}`);
  return v;
}

function lum(h: string): number {
  const c = [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16) / 255).map((x) => (x <= 0.03928 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4));
  return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
}

export function ratio(a: string, b: string): number {
  const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
}

const SURFACES = ["--color-bg", "--color-surface", "--color-surface-raised", "--color-surface-sunken"];
// Every color used for text must pass AA (4.5:1) on every surface it can sit on.
const TEXT = ["--color-text", "--color-text-secondary", "--color-text-muted", "--color-accent-text", "--color-success", "--color-warning", "--color-error", "--color-info"];

describe("contrast (WCAG AA)", () => {
  for (const [theme, tk] of [
    ["dark", dark],
    ["light", light],
  ] as const) {
    for (const surface of SURFACES) {
      for (const fg of TEXT) {
        it(`${theme}: ${fg} on ${surface}`, () => {
          expect(ratio(hex(tk, fg), hex(tk, surface))).toBeGreaterThanOrEqual(4.5);
        });
      }
    }
    it(`${theme}: counts on the accent`, () => {
      expect(ratio(hex(tk, "--color-on-accent"), hex(tk, "--color-accent"))).toBeGreaterThanOrEqual(4.5);
    });
    it(`${theme}: main button text`, () => {
      expect(ratio(hex(tk, "--color-on-primary"), hex(tk, "--color-primary"))).toBeGreaterThanOrEqual(4.5);
      expect(ratio(hex(tk, "--color-on-primary"), hex(tk, "--color-primary-hover"))).toBeGreaterThanOrEqual(4.5);
    });
    it(`${theme}: focus ring is visible (3:1)`, () => {
      expect(ratio(hex(tk, "--color-focus"), hex(tk, "--color-bg"))).toBeGreaterThanOrEqual(3);
      expect(ratio(hex(tk, "--color-focus"), hex(tk, "--color-surface"))).toBeGreaterThanOrEqual(3);
    });
    it(`${theme}: strong borders on controls (3:1 against the page is not required, but 1.5:1 keeps them seen)`, () => {
      expect(ratio(hex(tk, "--color-border-strong"), hex(tk, "--color-surface"))).toBeGreaterThanOrEqual(1.5);
    });
  }
  it("white on the brand orange is not enough for small text", () => {
    expect(ratio("#ffffff", "#ec6b2d")).toBeLessThan(4.5);
  });
  it("white on the danger fill passes", () => {
    expect(ratio("#ffffff", hex(dark, "--color-error-fill"))).toBeGreaterThanOrEqual(4.5);
  });
});
