import { useState } from "react";
import { api } from "../backend";
import { EmptyState, PageHead, Stat } from "../design/kit";
import { providerName } from "../domain/providers";
import { t } from "../i18n";
import { useStore } from "../store";
import { num } from "../ui/format";
import { useData } from "../ui/useData";

const PURPOSE: Record<string, string> = { cv: "Reading your CV", tailor: "CV and letter advice", classify: "Sector classification", why: "Application paragraph", test: "Connection test" };

/** Where AI tokens go. Cached answers cost nothing. */
export function UsageScreen() {
  const [days, setDays] = useState(30);
  const ai = useStore((s) => s.ai);
  const { data } = useData(() => api.aiUsage(days), [days]);
  const rows = data ?? [];
  const calls = rows.reduce((s, r) => s + r.calls, 0);
  const cached = rows.reduce((s, r) => s + r.cached, 0);
  const tokens = rows.reduce((s, r) => s + r.tokens, 0);
  return (
    <div className="page">
      <PageHead
        title={t("AI usage")}
        lead={t("The app uses AI only where rules cannot do the job, sends the shortest useful text, and reuses answers. Here is what that cost.")}
        actions={
          <select value={days} onChange={(e) => setDays(Number(e.target.value))} aria-label={t("Period")}>
            <option value={1}>{t("Today")}</option>
            <option value={7}>{t("7 days")}</option>
            <option value={30}>{t("30 days")}</option>
          </select>
        }
      />
      <div className="stats">
        <Stat label={t("Requests")} value={num(calls)} />
        <Stat label={t("Answered from the cache")} value={calls ? `${Math.round((cached / calls) * 100)}%` : "—"} note={t("{n} requests at no cost", { n: num(cached) })} />
        <Stat label={t("Tokens")} value={num(tokens)} note={ai?.dailyBudget ? t("Daily budget: {n}", { n: num(ai.dailyBudget) }) : undefined} />
      </div>
      {rows.length === 0 ? (
        <EmptyState title={t("No AI used in this period")} />
      ) : (
        <div className="table-wrap">
          <table className="table table-compact">
            <thead>
              <tr>
                <th>{t("For")}</th>
                <th>{t("Provider")}</th>
                <th>{t("Model")}</th>
                <th>{t("Requests")}</th>
                <th>{t("From cache")}</th>
                <th>{t("Tokens")}</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((r, i) => (
                <tr key={i}>
                  <td>{t(PURPOSE[r.purpose] ?? r.purpose)}</td>
                  <td className="small">{providerName(r.provider)}</td>
                  <td className="small">
                    <code>{r.model}</code>
                  </td>
                  <td className="num">{num(r.calls)}</td>
                  <td className="num">{num(r.cached)}</td>
                  <td className="num">{num(r.tokens)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
}
