/// <reference types="node" />
import { fileURLToPath } from "node:url";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { fr } from "./fr";
import { NAV, PLACES } from "../screens/nav";
import { SHORTCUTS } from "../screens/shortcuts";
import * as L from "../screens/labels";
import { PROVIDERS } from "../domain/providers";
import { MAIL_PRESETS } from "../domain/mailPresets";

function files(dir: string): string[] {
  return readdirSync(dir).flatMap((f: string) => {
    const p = join(dir, f);
    return statSync(p).isDirectory() ? files(p) : /\.tsx?$/.test(f) && !f.endsWith(".test.ts") ? [p] : [];
  });
}

/** Every literal passed to t() or tn(), plus strings kept in data tables. */
export function keys(): string[] {
  const found = new Set<string>();
  for (const f of files(fileURLToPath(new URL("..", import.meta.url)))) {
    const text = readFileSync(f, "utf8");
    for (const m of text.matchAll(/\bt\(\s*"((?:[^"\\]|\\.)*)"/g)) found.add(JSON.parse(`"${m[1]}"`));
    for (const m of text.matchAll(/\btn\(\s*[^,]+,\s*"((?:[^"\\]|\\.)*)",\s*"((?:[^"\\]|\\.)*)"/g)) {
      found.add(JSON.parse(`"${m[1]}"`));
      found.add(JSON.parse(`"${m[2]}"`));
    }
  }
  for (const n of [...NAV, ...PLACES]) found.add(n.label);
  for (const g of SHORTCUTS) {
    found.add(g.group);
    for (const [, what] of g.keys) found.add(what);
  }
  for (const table of [L.STATUS_LABEL, L.KIND_LABEL, L.ROLE_LABEL, L.MESSAGE_STATUS, L.SCHEDULE_LABEL, L.PERMISSION_LABEL, L.COLLECTS_LABEL, L.SOURCE_KIND_LABEL, L.SIGNAL_LABEL, L.REASON_LABEL, L.RUN_STATUS, L.DISCOVERED_STATUS]) for (const v of Object.values(table)) found.add(v);
  for (const p of PROVIDERS) found.add(p.free);
  for (const m of MAIL_PRESETS) if (m.note) found.add(m.note);
  return [...found].sort();
}

describe("French interface", () => {
  it("has a French entry for every interface string", () => {
    const missing = keys().filter((k) => !(k in fr));
    expect(missing).toEqual([]);
  });

  it("keeps every {placeholder} in the translation", () => {
    for (const [en, tr] of Object.entries(fr)) {
      const want = (en.match(/\{\w+\}/g) ?? []).sort().join();
      const got = (tr.match(/\{\w+\}/g) ?? []).sort().join();
      expect(got, en).toBe(want);
    }
  });
});
