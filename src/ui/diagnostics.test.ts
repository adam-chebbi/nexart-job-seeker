import { describe, expect, it } from "vitest";
import { diagnostics, redact } from "./diagnostics";

describe("problem reports mask personal details", () => {
  it("masks emails, keys, phones and the Windows user name, keeps dates and versions", () => {
    const out = redact("amira@monmail.tn C:\\Users\\amira\\AppData ghp_abcdefghijklmnop1234 +216 22 123 456 06 12 34 56 78 2026-12-25 v1.0.0");
    expect(out).not.toContain("amira@");
    expect(out).not.toContain("\\amira\\");
    expect(out).not.toContain("ghp_abc");
    expect(out).not.toContain("22 123 456");
    expect(out).not.toContain("06 12 34");
    expect(out).toContain("2026-12-25");
    expect(out).toContain("v1.0.0");
  });
  it("builds a readable report", () => {
    const text = diagnostics({ version: "1.0.0", os: "windows x86_64", generated: 0, level: "warn", checks: [{ id: "email", label: "Email", status: "warn", detail: "No mailbox" }], errors: [{ id: 1, at: 0, area: "update", message: "failed for rh@acme.tn", detail: "", version: "1.0.0" }], lastSession: null });
    expect(text).toContain("[warn] Email: No mailbox");
    expect(text).toContain("[email]");
  });
});
