import type { HealthReport } from "../backend/types";

/** Masks emails, keys, tokens and the Windows user name before anything is copied or reported. */
export function redact(text: string): string {
  return text
    .replace(/[A-Z0-9._%+-]+@[A-Z0-9.-]+\.[A-Z]{2,}/gi, "[email]")
    .replace(/\b(ghp|gho|github_pat|sk|gsk|xai|AIza)[-_A-Za-z0-9]{12,}/g, "[secret]")
    .replace(/(Users[\\/])[^\\/\s]+/gi, "$1[you]")
    .replace(/(?:\+|\b00)\d{2,3}[\s.-]?\d{1,2}[\s.-]?\d{3}[\s.-]?\d{3,4}\b/g, "[phone]")
    .replace(/\b0[1-9](?:[\s.]\d{2}){4}\b/g, "[phone]");
}

export function diagnostics(r: HealthReport): string {
  const lines = [
    `Nexart Job Seeker ${r.version} · ${r.os} · ${new Date(r.generated).toISOString()}`,
    "",
    "Checks:",
    ...r.checks.map((c) => `- [${c.status}] ${c.label}: ${c.detail}`),
  ];
  if (r.lastSession) lines.push("", `Last session: ${r.lastSession}`);
  if (r.errors.length) {
    lines.push("", "Recent errors:");
    for (const e of r.errors.slice(0, 15)) lines.push(`- ${new Date(e.at).toISOString()} [${e.area}] v${e.version} ${e.message}${e.detail ? `\n  ${e.detail.split("\n").slice(0, 4).join("\n  ")}` : ""}`);
  }
  return redact(lines.join("\n"));
}
