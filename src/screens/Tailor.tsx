import { useEffect, useState } from "react";
import { api, type CompanyDetail, type Suggestion } from "../backend";
import { Alert, EmptyState, Icon, PageHead, Pill, Skeleton, copyText, toast } from "../design/kit";
import { sectorLabel } from "../domain/sectors";
import { getLang, t } from "../i18n";
import { useStore } from "../store";
import { fold } from "../domain/cv/parse";
import { useData } from "../ui/useData";

/**
 * Per-company advice for the CV and the motivation letter. A free reading
 * (no AI) always works; the AI version uses your free provider and is cached.
 */
export function TailorScreen() {
  const { arg, profile, go, ai } = useStore();
  const [companyId, setCompanyId] = useState<number | null>(arg ? Number(arg) : null);
  const [q, setQ] = useState("");
  const { data: picks } = useData(() => api.companiesList({ q, country: profile.country || null, regions: [], delegations: [], sectors: [], sizes: [], kinds: [], statuses: q ? [] : ["target", "applied", "replied", "interview"], contact: "", hiring: false, minScore: 0, bbox: null, withCoords: false, sort: "score", limit: 12, offset: 0 }), [q]);
  const { data: d } = useData(() => (companyId ? api.companyGet(companyId) : Promise.resolve(null)), [companyId]);
  const [jobId, setJobId] = useState<number | null>(null);
  const [lang, setLang] = useState<"fr" | "en">(getLang());
  const [s, setS] = useState<Suggestion | null>(null);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    setS(null);
    setJobId(null);
  }, [companyId]);
  const hasAi = !!ai && (ai.chain.length > 0 || Object.values(ai.keys).some(Boolean));

  const run = async (fresh: boolean) => {
    if (!companyId) return;
    setBusy(true);
    try {
      setS(await api.aiSuggest(companyId, jobId, lang, fresh));
    } catch (e) {
      toast((e as Error).message, "error");
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="page page-wide">
      <PageHead title={t("CV and letter for one company")} lead={t("What to put forward for this company, from the facts collected and your profile. You stay the author: copy what helps, ignore the rest.")} />
      {!profile.skills.length && (
        <Alert tone="warning" action={<button className="btn btn-small" onClick={() => go("settings", "profile")}>{t("Complete my profile")}</button>}>
          {t("Your profile has no skills yet; advice will be generic.")}
        </Alert>
      )}
      <div className="split">
        <aside className="panel">
          <input type="search" placeholder={t("Find a company…")} value={q} onChange={(e) => setQ(e.target.value)} aria-label={t("Find a company")} />
          <ul className="pick-list" role="listbox" aria-label={t("Companies")}>
            {(picks?.rows ?? []).map((c) => (
              <li key={c.id} role="option" aria-selected={c.id === companyId} className={c.id === companyId ? "on" : ""} onClick={() => setCompanyId(c.id)}>
                <span className="truncate">{c.name}</span>
                <span className="muted small">{c.score}</span>
              </li>
            ))}
          </ul>
          {!q && <p className="caption">{t("Showing your targets and applications. Type to search all companies.")}</p>}
        </aside>
        <section>
          {!companyId ? (
            <EmptyState icon={<Icon name="doc" size={28} />} title={t("Choose a company")} />
          ) : !d ? (
            <Skeleton rows={5} />
          ) : (
            <>
              <h2 className="title">{d.company.name}</h2>
              <p className="muted">{[sectorLabel(d.company.sector), d.company.activity, d.company.city].filter(Boolean).join(" · ")}</p>
              <div className="row-gap toolbar">
                {d.jobs.length > 0 && (
                  <select value={jobId ?? ""} onChange={(e) => setJobId(e.target.value ? Number(e.target.value) : null)} aria-label={t("Offer")}>
                    <option value="">{t("Spontaneous application")}</option>
                    {d.jobs.map((j) => (
                      <option key={j.id} value={j.id}>
                        {j.title}
                      </option>
                    ))}
                  </select>
                )}
                <select value={lang} onChange={(e) => setLang(e.target.value as "fr" | "en")} aria-label={t("Language")}>
                  <option value="fr">Français</option>
                  <option value="en">English</option>
                </select>
                <button className={`btn btn-primary ${busy ? "is-loading" : ""}`} disabled={busy || !hasAi} onClick={() => void run(false)} title={hasAi ? undefined : t("Connect a free AI provider in Settings")}>
                  <Icon name="ai" /> {t("Suggest with AI")}
                </button>
                {s && (
                  <button className="btn btn-ghost" disabled={busy} onClick={() => void run(true)}>
                    {t("Try again")}
                  </button>
                )}
              </div>
              <FreeReading d={d} jobId={jobId} />
              {s && <AiAdvice s={s} />}
            </>
          )}
        </section>
      </div>
    </div>
  );
}

/** No AI: which of your skills the company's own words mention, and which of its words your CV lacks. */
function FreeReading({ d, jobId }: { d: CompanyDetail; jobId: number | null }) {
  const profile = useStore((s) => s.profile);
  const job = d.jobs.find((j) => j.id === jobId);
  const text = fold([d.company.activity, d.company.description, job?.title, job?.description, ...d.signals.slice(0, 3).map((x) => x.title)].filter(Boolean).join(" "));
  const matched = profile.skills.filter((k) => text.includes(fold(k)));
  const words = [...new Set(text.match(/[a-z][a-z+#.-]{3,}/g) ?? [])];
  const STOP = new Set(["pour", "avec", "dans", "les", "des", "une", "sont", "nous", "vous", "votre", "notre", "this", "that", "with", "from", "your", "have", "will", "their", "plus", "tout", "tous", "sous", "chez", "leur", "leurs", "ainsi", "entre", "aussi", "comme", "etre", "avoir", "faire", "company", "societe", "entreprise", "services", "service"]);
  const cv = fold([profile.headline, profile.summary, ...profile.skills, ...profile.experiences.map((e) => e.title)].join(" "));
  const missing = words.filter((w) => !STOP.has(w) && !cv.includes(w)).slice(0, 12);
  return (
    <section className="panel">
      <h3 className="section-h">{t("Free reading (no AI)")}</h3>
      <p>
        <strong>{t("Your skills they mention")}:</strong> {matched.length ? matched.map((m) => <Pill key={m} tone="success">{m}</Pill>) : <span className="muted">{t("none found in their public text")}</span>}
      </p>
      <p>
        <strong>{t("Their words missing from your CV")}:</strong> {missing.length ? missing.map((m) => <Pill key={m}>{m}</Pill>) : <span className="muted">—</span>}
      </p>
      <p className="caption">{t("Add a missing word only if it is true for you. Honest CVs get interviews that go well.")}</p>
    </section>
  );
}

function AiAdvice({ s }: { s: Suggestion }) {
  const block = (label: string, text?: string) =>
    text ? (
      <div className="advice">
        <div className="row-between">
          <h3 className="section-h">{label}</h3>
          <button className="btn btn-ghost btn-small" onClick={() => void copyText(text)}>
            <Icon name="copy" size={14} /> {t("Copy")}
          </button>
        </div>
        <p className="pre">{text}</p>
      </div>
    ) : null;
  return (
    <section className="panel">
      <p className="caption">
        {s.cached ? t("From the cache (no tokens used).") : t("Written by {model}.", { model: s.model ?? "AI" })} {t("Check every sentence before using it.")}
      </p>
      {block(t("CV headline"), s.headline)}
      {block(t("CV summary"), s.summary)}
      {s.highlight?.length ? (
        <div className="advice">
          <h3 className="section-h">{t("Put forward")}</h3>
          <ul>
            {s.highlight.map((h) => (
              <li key={h}>{h}</li>
            ))}
          </ul>
        </div>
      ) : null}
      {s.addKeywords?.length ? (
        <p>
          <strong>{t("Keywords to add if true")}:</strong> {s.addKeywords.map((k) => <Pill key={k}>{k}</Pill>)}
        </p>
      ) : null}
      {block(t("Email subject"), s.subject)}
      {block(t("Motivation letter"), s.letter)}
    </section>
  );
}
