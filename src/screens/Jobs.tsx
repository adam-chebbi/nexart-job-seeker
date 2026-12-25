import { useEffect, useState } from "react";
import { api, openExternal, type JobFilter } from "../backend";
import { Alert, EmptyState, Icon, PageHead, Pill, Skeleton } from "../design/kit";
import { CONTRACTS_FR, CONTRACTS_TN } from "../domain/sectors";
import { fmtDate, t, tn } from "../i18n";
import { useStore } from "../store";
import { useData } from "../ui/useData";
import { ScoreBadge } from "./labels";

const JOB_STATUS: Record<string, string> = { new: "New", saved: "Saved", applied: "Applied", hidden: "Hidden" };

/** Offers collected from official job APIs, company career pages and structured data. */
export function JobsScreen() {
  const { profile, openCompany, go } = useStore();
  const [q, setQ] = useState("");
  const [f, setF] = useState<JobFilter>({ q: "", country: profile.country || null, regions: [], contracts: [], days: 30, statuses: ["new", "saved", "applied"], limit: 200, offset: 0 });
  useEffect(() => {
    const h = setTimeout(() => setF((x) => ({ ...x, q })), 220);
    return () => clearTimeout(h);
  }, [q]);
  const { data: page, error, reload } = useData(() => api.jobsList(f), [JSON.stringify(f)]);
  const contracts = profile.country === "TN" ? CONTRACTS_TN : CONTRACTS_FR;
  const setStatus = async (id: number, s: string) => {
    await api.jobSetStatus(id, s);
    reload();
  };

  return (
    <div className="page page-wide">
      <PageHead title={t("Job offers")} lead={t("Offers from official job services, company career pages and public job data. Matched against your target roles and skills.")} actions={<button className="btn" onClick={() => go("sources")}><Icon name="connections" /> {t("Job sources")}</button>} />
      <div className="filters" role="search">
        <input type="search" className="filter-q" placeholder={t("Title, skill, company…")} value={q} onChange={(e) => setQ(e.target.value)} aria-label={t("Search offers")} />
        <select value={f.contracts[0] ?? ""} onChange={(e) => setF({ ...f, contracts: e.target.value ? [e.target.value] : [] })} aria-label={t("Contract")}>
          <option value="">{t("Any contract")}</option>
          {contracts.map((c) => (
            <option key={c}>{c}</option>
          ))}
        </select>
        <select value={String(f.days)} onChange={(e) => setF({ ...f, days: Number(e.target.value) })} aria-label={t("Posted")}>
          <option value="7">{t("Last 7 days")}</option>
          <option value="30">{t("Last 30 days")}</option>
          <option value="90">{t("Last 90 days")}</option>
          <option value="0">{t("Any time")}</option>
        </select>
        <select value={f.statuses.join(",")} onChange={(e) => setF({ ...f, statuses: e.target.value.split(",") })} aria-label={t("Status")}>
          <option value="new,saved,applied">{t("Not hidden")}</option>
          <option value="saved">{t("Saved")}</option>
          <option value="applied">{t("Applied")}</option>
          <option value="hidden">{t("Hidden")}</option>
        </select>
      </div>
      {error && <Alert tone="error">{error}</Alert>}
      {!page ? (
        <Skeleton rows={8} />
      ) : page.rows.length === 0 ? (
        <EmptyState icon={<Icon name="work" size={28} />} title={t("No offer here yet")} body={t("In France, add your free France Travail key in the Source manager. In Tunisia, offers come from company career pages and the assisted links (Tanitjobs, Keejob, emploi.nat.tn) you open yourself.")} />
      ) : (
        <>
          <p className="muted">{tn(page.total, "{n} offer", "{n} offers")}</p>
          <div className="table-wrap">
            <table className="table table-compact">
              <thead>
                <tr>
                  <th>{t("Match")}</th>
                  <th>{t("Offer")}</th>
                  <th>{t("Company")}</th>
                  <th>{t("Place")}</th>
                  <th>{t("Contract")}</th>
                  <th>{t("Posted")}</th>
                  <th>
                    <span className="sr-only">{t("Actions")}</span>
                  </th>
                </tr>
              </thead>
              <tbody>
                {page.rows.map((j) => (
                  <tr key={j.id}>
                    <td>
                      <ScoreBadge score={j.matchScore} />
                    </td>
                    <td>
                      {j.url ? (
                        <button className="link row-link" onClick={() => void openExternal(j.url!)}>
                          {j.title}
                        </button>
                      ) : (
                        <strong>{j.title}</strong>
                      )}
                      {j.status !== "new" && <Pill>{t(JOB_STATUS[j.status] ?? j.status)}</Pill>}
                      <div className="muted small">{j.sourceId}</div>
                    </td>
                    <td className="small">
                      {j.companyId ? (
                        <button className="link" onClick={() => openCompany(j.companyId!)}>
                          {j.companyName}
                        </button>
                      ) : (
                        j.companyName
                      )}
                    </td>
                    <td className="small">{j.location ?? "—"}</td>
                    <td className="small">{[j.contract, j.remote].filter(Boolean).join(" · ") || "—"}</td>
                    <td className="small">{j.postedAt ? fmtDate(j.postedAt) : "—"}</td>
                    <td className="row-actions">
                      {j.companyId && (
                        <button className="btn btn-small" onClick={() => go("outreach", `jobs:${j.id}`)} title={t("Write an application for this offer")}>
                          <Icon name="send" size={14} />
                          <span className="sr-only">{t("Apply")}</span>
                        </button>
                      )}
                      <button className="btn btn-small btn-ghost" onClick={() => void setStatus(j.id, j.status === "saved" ? "new" : "saved")} aria-pressed={j.status === "saved"}>
                        {j.status === "saved" ? t("Saved") : t("Save")}
                      </button>
                      <button className="btn btn-small btn-ghost" onClick={() => void setStatus(j.id, j.status === "hidden" ? "new" : "hidden")}>
                        {j.status === "hidden" ? t("Show") : t("Hide")}
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </>
      )}
    </div>
  );
}
