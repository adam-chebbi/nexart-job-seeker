import { useState } from "react";
import { api, openExternal, type ErrorRow } from "../backend";
import { Alert, EmptyState, Icon, PageHead, Skeleton, confirmAction, copyText } from "../design/kit";
import { fmtDate, t } from "../i18n";
import { useStore, type Screen } from "../store";
import { diagnostics, redact } from "../ui/diagnostics";
import { useData } from "../ui/useData";

// Health monitor: is everything working, what failed, did the last session
// end cleanly. Nothing is sent anywhere by itself: "Report on GitHub" opens a
// pre-filled issue in the browser, with personal details masked, and the
// person decides whether to post it.

const REPO = "https://github.com/adam-chebbi/nexart-job-seeker";

const AREA_LABEL: Record<string, string> = { interface: "Interface", screen: "Screen", crash: "Crash", update: "Update", source: "Source", email: "Email", ai: "AI" };

export function HealthScreen() {
  const { go, refreshHealth } = useStore();
  const [nonce, setNonce] = useState(0);
  const { data, reload } = useData(() => api.healthReport(), [nonce]);
  const refresh = () => {
    setNonce((n) => n + 1);
    void refreshHealth();
  };
  const report = () => {
    if (!data) return;
    const body = `**What happened**\n\n(Describe what you were doing.)\n\n**Diagnostics** (personal details masked)\n\n\`\`\`\n${diagnostics(data).slice(0, 5500)}\n\`\`\``;
    const title = data.errors[0] ? `[${data.version}] ${redact(data.errors[0].message).slice(0, 80)}` : `[${data.version}] Problem report`;
    void openExternal(`${REPO}/issues/new?title=${encodeURIComponent(title)}&body=${encodeURIComponent(body)}`);
  };
  const clear = async () => {
    if (!(await confirmAction({ title: t("Clear the error log?"), body: t("The list of past errors is emptied. Checks keep running."), confirm: t("Clear") }))) return;
    await api.errorsClear();
    refresh();
  };
  return (
    <div className="page page-wide">
      <PageHead
        title={t("Health")}
        lead={t("Checks every part of the app every 15 minutes, keeps a log of errors, and tells you if the last session ended badly. Nothing is sent anywhere unless you report it yourself.")}
        actions={
          <>
            <button className="btn" onClick={refresh}>
              <Icon name="refresh" size={14} /> {t("Check now")}
            </button>
            <button className="btn" disabled={!data} onClick={() => data && void copyText(diagnostics(data), t("Diagnostics copied, personal details masked"))}>
              <Icon name="copy" size={14} /> {t("Copy diagnostics")}
            </button>
            <button className="btn btn-primary" disabled={!data} onClick={report}>
              <Icon name="external" size={14} /> {t("Report on GitHub")}
            </button>
          </>
        }
      />
      {!data ? (
        <Skeleton rows={6} />
      ) : (
        <>
          {data.lastSession && (
            <Alert
              tone="warning"
              title={t("The last session ended badly")}
              action={
                <button className="btn btn-small" onClick={() => void api.healthDismissSession().then(refresh)}>
                  {t("Got it")}
                </button>
              }
            >
              {t(data.lastSession.split("\n")[0])} {t("Your data is safe: the database writes every change at once. If it happens again, report it.")}
            </Alert>
          )}
          <p className="caption">
            {t("Version {v} · {os} · checked {when}", { v: data.version, os: data.os, when: fmtDate(data.generated, { timeStyle: "medium" }) })}
          </p>
          <ul className="health-checks">
            {data.checks.map((c) => (
              <li key={c.id} className={`health-check is-${c.status}`}>
                <span className={`dot ${c.status === "ok" ? "done" : c.status === "warn" ? "warn" : "failed"}`} aria-hidden />
                <div className="min0">
                  <h3>
                    {t(c.label)} <span className="sr-only">{c.status === "ok" ? t("works") : c.status === "warn" ? t("needs a look") : t("failed")}</span>
                  </h3>
                  <p className="small muted">{c.detail}</p>
                  {c.screen && c.status !== "ok" && (
                    <button className="link small" onClick={() => go(c.screen as Screen)}>
                      {t("Open")} →
                    </button>
                  )}
                </div>
              </li>
            ))}
          </ul>
          <div className="row-between">
            <h2 className="section-h">{t("Error log")}</h2>
            {data.errors.length > 0 && (
              <button className="btn btn-small btn-ghost" onClick={() => void clear().then(reload)}>
                {t("Clear the log")}
              </button>
            )}
          </div>
          {data.errors.length === 0 ? <EmptyState title={t("No errors recorded")} body={t("Failures of screens, updates, crashes and interface errors appear here, newest first.")} /> : <ErrorTable rows={data.errors} />}
        </>
      )}
    </div>
  );
}

function ErrorTable({ rows }: { rows: ErrorRow[] }) {
  return (
    <div className="table-wrap">
      <table className="table table-compact health-log">
        <thead>
          <tr>
            <th>{t("When")}</th>
            <th>{t("Where")}</th>
            <th>{t("What")}</th>
            <th>{t("Version")}</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((e) => (
            <tr key={e.id}>
              <td className="nowrap">{fmtDate(e.at, { dateStyle: "short", timeStyle: "short" })}</td>
              <td>{t(AREA_LABEL[e.area] ?? e.area)}</td>
              <td>
                {t(e.message)}
                {e.detail && (
                  <details>
                    <summary className="small muted">{t("Details")}</summary>
                    <pre>{e.detail}</pre>
                  </details>
                )}
              </td>
              <td className="nowrap">{e.version}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
