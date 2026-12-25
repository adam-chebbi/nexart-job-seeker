import { useEffect, useState } from "react";
import { api, openExternal } from "../backend";
import { Alert, EmptyState, Icon, PageHead, Pill, Skeleton, Tabs } from "../design/kit";
import { fmtDate, t, tn } from "../i18n";
import { useStore } from "../store";
import { useData } from "../ui/useData";
import { SIGNAL_LABEL } from "./labels";

type Tab = "tenders" | "news" | "changes";

/** Public tenders, business news and changes: where the next hires come from. */
export function MarketScreen() {
  const [tab, setTab] = useState<Tab>("news");
  return (
    <div className="page page-wide">
      <PageHead title={t("Tenders and news")} lead={t("A company that wins a tender, raises funds or opens a site will hire soon. These signals help you write before the offer exists.")} />
      <Tabs
        items={[
          { id: "news", label: t("Business news") },
          { id: "tenders", label: t("Public tenders") },
          { id: "changes", label: t("Changes detected") },
        ]}
        value={tab}
        onChange={(v) => setTab(v as Tab)}
        label={t("Market")}
      />
      {tab === "tenders" && <Tenders />}
      {tab === "news" && <News />}
      {tab === "changes" && <Changes />}
    </div>
  );
}

function Tenders() {
  const [q, setQ] = useState("");
  const [qq, setQq] = useState("");
  useEffect(() => {
    const h = setTimeout(() => setQq(q), 220);
    return () => clearTimeout(h);
  }, [q]);
  const { data, error } = useData(() => api.tendersList(qq), [qq]);
  return (
    <>
      <input type="search" className="filter-q" placeholder={t("Buyer, subject…")} value={q} onChange={(e) => setQ(e.target.value)} aria-label={t("Search tenders")} />
      {error && <Alert tone="error">{error}</Alert>}
      {!data ? (
        <Skeleton rows={6} />
      ) : data.length === 0 ? (
        <EmptyState title={t("No tender yet")} body={t("France: BOAMP (official bulletin). Tunisia: TUNEPS, once you set its extraction rules in the Scraper builder.")} />
      ) : (
        <div className="table-wrap">
          <table className="table table-compact">
            <thead>
              <tr>
                <th>{t("Subject")}</th>
                <th>{t("Buyer")}</th>
                <th>{t("Deadline")}</th>
                <th>{t("Published")}</th>
              </tr>
            </thead>
            <tbody>
              {data.map((x) => (
                <tr key={x.id}>
                  <td>
                    {x.url ? (
                      <button className="link row-link" onClick={() => void openExternal(x.url!)}>
                        {x.title}
                      </button>
                    ) : (
                      x.title
                    )}
                    <div className="muted small">{[x.reference, x.category, x.region].filter(Boolean).join(" · ")}</div>
                  </td>
                  <td className="small">{x.buyer}</td>
                  <td className="small">{x.deadline ? <span className={x.deadline < Date.now() ? "muted" : ""}>{fmtDate(x.deadline)}</span> : "—"}</td>
                  <td className="small">{x.publishedAt ? fmtDate(x.publishedAt) : "—"}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </>
  );
}

function News() {
  const [kind, setKind] = useState<string | null>(null);
  const openCompany = useStore((s) => s.openCompany);
  const { data, error } = useData(() => api.signalsList(kind), [kind]);
  return (
    <>
      <div className="chips" role="group" aria-label={t("Kind of news")}>
        <button className="chip" aria-pressed={kind === null} onClick={() => setKind(null)}>
          {t("All")}
        </button>
        {Object.entries(SIGNAL_LABEL).map(([k, v]) => (
          <button key={k} className="chip" aria-pressed={kind === k} onClick={() => setKind(k)}>
            {t(v)}
          </button>
        ))}
      </div>
      {error && <Alert tone="error">{error}</Alert>}
      {!data ? (
        <Skeleton rows={6} />
      ) : data.length === 0 ? (
        <EmptyState title={t("No news yet")} body={t("Turn on the news source of your country; feeds are read once a day.")} />
      ) : (
        <ul className="news-list">
          {data.map((s) => (
            <li key={s.id}>
              <div className="row-gap">
                <Pill tone={s.kind === "risk" ? "warning" : s.kind === "hiring" ? "info" : s.kind === "funding" || s.kind === "expansion" ? "success" : "neutral"}>{t(SIGNAL_LABEL[s.kind] ?? "News")}</Pill>
                <button className="link" onClick={() => void openExternal(s.url)}>
                  {s.title}
                </button>
              </div>
              {s.summary && <p className="small muted clamp-2">{s.summary}</p>}
              <div className="small muted row-gap">
                <span>{s.publishedAt ? fmtDate(s.publishedAt) : ""}</span>
                <span>{s.sourceId}</span>
                {s.companyId && (
                  <button className="link" onClick={() => openCompany(s.companyId!)}>
                    <Icon name="company" size={14} /> {t("Open the company")}
                  </button>
                )}
              </div>
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

function Changes() {
  const { data, error } = useData(() => api.historyList());
  const openCompany = useStore((s) => s.openCompany);
  if (error) return <Alert tone="error">{error}</Alert>;
  if (!data) return <Skeleton rows={6} />;
  if (!data.length) return <EmptyState title={t("No change yet")} body={t("Change monitoring compares each company's facts and watched pages between runs.")} />;
  return (
    <>
      <p className="muted">{tn(data.length, "{n} change", "{n} changes")}</p>
      <ol className="history">
        {data.map((h) => (
          <li key={h.id}>
            <span className="muted small">{fmtDate(h.at, { dateStyle: "medium", timeStyle: "short" })}</span>
            <span>
              {h.entity === "company" ? (
                <button className="link" onClick={() => openCompany(h.entityId)}>
                  {h.entityName}
                </button>
              ) : (
                h.entityName
              )}{" "}
              · <strong>{h.field}</strong>: {h.old ? <del>{h.old}</del> : null} {h.new ? <ins>{h.new}</ins> : null}
            </span>
            <span className="muted small">{h.sourceId}</span>
          </li>
        ))}
      </ol>
    </>
  );
}
