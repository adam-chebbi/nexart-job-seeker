import { useEffect, useRef, useState } from "react";
import { api, openExternal, type CompanyDetail, type Evidence } from "../backend";
import { Alert, EmptyState, Icon, Pill, Skeleton, Tabs, copyText, toast, useFocusTrap } from "../design/kit";
import { STATUSES, sectorLabel } from "../domain/sectors";
import { fmtDate, t, tn } from "../i18n";
import { useStore } from "../store";
import { ago } from "../ui/format";
import { useData } from "../ui/useData";
import { KIND_LABEL, MESSAGE_STATUS, REASON_LABEL, ROLE_LABEL, STATUS_LABEL, SIGNAL_LABEL, ScoreBadge } from "./labels";

type Tab = "facts" | "people" | "activity" | "history";

const FIELD_LABEL: Record<string, string> = {
  name: "Name", legal_id: "Registration number", sector: "Sector", sector_code: "Activity code", size: "Size", activity: "Activity", address: "Address", city: "City", postcode: "Postcode",
  website: "Website", phone: "Phone", email: "Email", linkedin: "LinkedIn page", description: "Description", careers_url: "Careers page", hiring: "Hiring", lat: "Position", contact: "Contact",
};

/** One company, every fact with where it came from. */
export function CompanyDrawer({ id, onClose }: { id: number; onClose(): void }) {
  const box = useRef<HTMLElement>(null);
  useFocusTrap(box);
  const [tab, setTab] = useState<Tab>("facts");
  const { data: d, error, reload } = useData(() => api.companyGet(id), [id]);
  const go = useStore((s) => s.go);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);
  useEffect(() => box.current?.focus(), [id]);

  const setStatus = async (status: string) => {
    await api.companyUpdate(id, { status });
    toast(t("Status: {s}", { s: t(STATUS_LABEL[status]) }), "success");
    reload();
    useStore.getState().bump();
  };

  return (
    <aside ref={box} className="drawer company-drawer" role="dialog" aria-modal="false" aria-label={d?.company.name ?? t("Company")} tabIndex={-1}>
      <div className="drawer-head">
        <div className="drawer-title">
          <h2 className="title truncate">{d?.company.name ?? "…"}</h2>
          {d && (
            <p className="muted small">
              {t(KIND_LABEL[d.company.kind] ?? "Company")} · {sectorLabel(d.company.sector)} · {[d.company.delegation ?? d.company.city, d.company.region].filter(Boolean).join(", ") || "—"}
            </p>
          )}
        </div>
        <button className="btn btn-ghost btn-small btn-icon" onClick={onClose} aria-label={t("Close")}>
          <Icon name="close" />
        </button>
      </div>
      {error && <Alert tone="error">{error}</Alert>}
      {!d ? (
        <Skeleton rows={6} />
      ) : (
        <>
          <div className="drawer-actions">
            <select value={d.company.status} onChange={(e) => void setStatus(e.target.value)} aria-label={t("Status")}>
              {STATUSES.map((s) => (
                <option key={s} value={s}>
                  {t(STATUS_LABEL[s])}
                </option>
              ))}
            </select>
            <button className="btn btn-small btn-primary" onClick={() => go("outreach", `companies:${id}`)}>
              <Icon name="send" size={14} /> {t("Prepare an application")}
            </button>
            <button className="btn btn-small" onClick={() => go("tailor", String(id))}>
              <Icon name="doc" size={14} /> {t("Tailor my CV")}
            </button>
            {d.company.website && (
              <button className="btn btn-small btn-ghost" onClick={() => void openExternal(d.company.website!)}>
                <Icon name="external" size={14} /> {t("Website")}
              </button>
            )}
          </div>
          {d.company.optedOut && <Alert tone="warning">{t("This company asked not to be contacted. It is never included in applications.")}</Alert>}
          <Why d={d} />
          <Tabs
            items={[
              { id: "facts", label: t("Facts and sources") },
              { id: "people", label: t("People"), count: d.contacts.length, tone: "quiet" },
              { id: "activity", label: t("Jobs and news"), count: d.jobs.length + d.signals.length, tone: "quiet" },
              { id: "history", label: t("History") },
            ]}
            value={tab}
            onChange={(v) => setTab(v as Tab)}
            label={t("Company details")}
          />
          <div className="drawer-body">
            {tab === "facts" && <Facts d={d} />}
            {tab === "people" && <People d={d} />}
            {tab === "activity" && <Activity d={d} />}
            {tab === "history" && <History d={d} />}
            <Notes id={id} initial={d.company.notes} />
          </div>
        </>
      )}
    </aside>
  );
}

function Why({ d }: { d: CompanyDetail }) {
  return (
    <section className="why" aria-label={t("Why this company")}>
      <ScoreBadge score={d.score} />
      <ul className="why-list">
        {d.reasons.length === 0 ? <li className="muted">{t("Few facts match your profile yet.")}</li> : d.reasons.map((r) => <li key={r}>{t(REASON_LABEL[r] ?? r)}</li>)}
      </ul>
    </section>
  );
}

function Facts({ d }: { d: CompanyDetail }) {
  const c = d.company;
  const byField = new Map<string, Evidence[]>();
  for (const e of d.evidence) byField.set(e.field, [...(byField.get(e.field) ?? []), e]);
  const rows: [string, string | null][] = [
    ["legal_id", c.legalId ? `${c.legalIdKind ? c.legalIdKind.toUpperCase() + " " : ""}${c.legalId}` : null],
    ["activity", c.activity],
    ["sector", c.sector ? `${sectorLabel(c.sector)}${c.classifiedBy ? ` (${c.classifiedBy === "ai" ? t("guessed by AI") : t("by rules, from its activity")})` : ""}` : null],
    ["size", c.size ? t("{n} employees", { n: c.size }) : null],
    ["address", [c.address, c.postcode, c.city].filter(Boolean).join(", ") || null],
    ["website", c.website],
    ["phone", c.phone],
    ["email", c.email],
    ["linkedin", c.linkedin],
    ["careers_url", c.careersUrl],
    ["description", c.description],
  ];
  const known = new Set(rows.map((r) => r[0]));
  const other = [...byField.keys()].filter((k) => !known.has(k) && k !== "name");
  return (
    <>
      <dl className="facts">
        {rows
          .filter(([, v]) => v)
          .map(([k, v]) => (
            <Fact key={k} label={t(FIELD_LABEL[k] ?? k)} value={v!} evidence={byField.get(k) ?? []} link={k === "website" || k === "linkedin" || k === "careers_url"} />
          ))}
        {other.map((k) => (
          <Fact key={k} label={t(FIELD_LABEL[k] ?? k)} value={byField.get(k)![0].value} evidence={byField.get(k)!} />
        ))}
      </dl>
      <h3 className="section-h">{t("Sources for this company")}</h3>
      <ul className="source-list small">
        {[...new Map(d.evidence.map((e) => [e.sourceId + e.url, e])).values()].map((e) => (
          <li key={e.sourceId + e.url}>
            <strong>{e.sourceName}</strong> · <button className="link" onClick={() => void openExternal(e.url)}>{shortUrl(e.url)}</button> · <span className="muted">{fmtDate(e.extractedAt)}</span>
          </li>
        ))}
        {d.evidence.length === 0 && <li className="muted">{t("No source recorded.")}</li>}
      </ul>
    </>
  );
}

function Fact({ label, value, evidence, link }: { label: string; value: string; evidence: Evidence[]; link?: boolean }) {
  const [open, setOpen] = useState(false);
  const values = new Set(evidence.map((e) => e.value.trim().toLowerCase()));
  return (
    <div className="fact">
      <dt>{label}</dt>
      <dd>
        <span className="fact-value">
          {link ? (
            <button className="link" onClick={() => void openExternal(value)}>
              {shortUrl(value)}
            </button>
          ) : (
            <span onDoubleClick={() => void copyText(value)}>{value}</span>
          )}
          {evidence.length > 0 && (
            <button className="btn btn-ghost btn-small prov" onClick={() => setOpen(!open)} aria-expanded={open} title={t("Where this comes from")}>
              {tn(evidence.length, "{n} source", "{n} sources")}
              {values.size > 1 && <Pill tone="warning">{t("Sources differ")}</Pill>}
            </button>
          )}
        </span>
        {open && (
          <ul className="evidence">
            {evidence.map((e, i) => (
              <li key={i}>
                <div>
                  <strong>{e.sourceName}</strong> · {fmtDate(e.extractedAt)}
                </div>
                <div className="small">
                  “{e.value}” — <button className="link" onClick={() => void openExternal(e.url)}>{shortUrl(e.url)}</button>
                </div>
                {e.snippet && <blockquote className="small muted">{e.snippet}</blockquote>}
              </li>
            ))}
          </ul>
        )}
      </dd>
    </div>
  );
}

function People({ d }: { d: CompanyDetail }) {
  if (!d.contacts.length) return <EmptyState title={t("No contact yet")} body={t("Website enrichment looks for public emails on the company's contact and careers pages.")} />;
  return (
    <ul className="people">
      {d.contacts.map((p) => (
        <li key={p.id} className={p.optedOut ? "muted" : ""}>
          <div className="row-between">
            <strong>{p.name || t("Generic address")}</strong>
            <Pill tone={p.roleKind === "hr" || p.roleKind === "recruiter" ? "info" : "neutral"}>{t(ROLE_LABEL[p.roleKind] ?? "Contact")}</Pill>
          </div>
          {p.role && <div className="small muted">{p.role}</div>}
          <div className="small row-gap">
            {p.email && (
              <button className="link" onClick={() => void copyText(p.email!)}>
                <Icon name="mail" size={14} /> {p.email}
              </button>
            )}
            {p.phone && <span>{p.phone}</span>}
            {p.linkedin && (
              <button className="link" onClick={() => void openExternal(p.linkedin!)}>
                LinkedIn
              </button>
            )}
            {p.optedOut && <Pill tone="warning">{t("Asked not to be contacted")}</Pill>}
          </div>
        </li>
      ))}
    </ul>
  );
}

function Activity({ d }: { d: CompanyDetail }) {
  return (
    <>
      <h3 className="section-h">{t("Job offers")}</h3>
      {d.jobs.length === 0 ? (
        <p className="muted">{t("No offer found. Most hiring is never advertised: a spontaneous application still makes sense.")}</p>
      ) : (
        <ul className="plain-list">
          {d.jobs.map((j) => (
            <li key={j.id}>
              <strong>{j.title}</strong> <span className="muted small">{[j.contract, j.location, j.postedAt ? fmtDate(j.postedAt) : null].filter(Boolean).join(" · ")}</span>
              {j.url && (
                <button className="link small" onClick={() => void openExternal(j.url!)}>
                  {t("Open the offer")}
                </button>
              )}
            </li>
          ))}
        </ul>
      )}
      <h3 className="section-h">{t("News")}</h3>
      {d.signals.length === 0 ? (
        <p className="muted">{t("No news linked to this company.")}</p>
      ) : (
        <ul className="plain-list">
          {d.signals.map((s) => (
            <li key={s.id}>
              <Pill tone={s.kind === "risk" ? "warning" : s.kind === "hiring" ? "info" : "neutral"}>{t(SIGNAL_LABEL[s.kind] ?? "News")}</Pill>{" "}
              <button className="link" onClick={() => void openExternal(s.url)}>
                {s.title}
              </button>{" "}
              <span className="muted small">{s.publishedAt ? fmtDate(s.publishedAt) : ""}</span>
            </li>
          ))}
        </ul>
      )}
      <h3 className="section-h">{t("Your messages")}</h3>
      {d.messages.length === 0 ? (
        <p className="muted">{t("No application sent to this company.")}</p>
      ) : (
        <ul className="plain-list">
          {d.messages.map((m) => (
            <li key={m.id}>
              <Pill tone={m.status === "replied" ? "success" : m.status === "bounced" ? "error" : "neutral"}>{t(MESSAGE_STATUS[m.status] ?? m.status)}</Pill> {m.subject}{" "}
              <span className="muted small">
                {m.toEmail} · {ago(m.sentAt ?? m.created)}
              </span>
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

function History({ d }: { d: CompanyDetail }) {
  if (!d.history.length) return <p className="muted">{t("No change recorded since this company was found.")}</p>;
  return (
    <ol className="history">
      {d.history.map((h) => (
        <li key={h.id}>
          <span className="muted small">{fmtDate(h.at, { dateStyle: "medium", timeStyle: "short" })}</span>
          <span>
            <strong>{t(FIELD_LABEL[h.field] ?? h.field)}</strong>: {h.old ? <del>{h.old}</del> : null} {h.new ? <ins>{h.new}</ins> : null}
          </span>
          <span className="muted small">{h.sourceId}</span>
        </li>
      ))}
    </ol>
  );
}

function Notes({ id, initial }: { id: number; initial: string }) {
  const [v, setV] = useState(initial);
  const [saved, setSaved] = useState(true);
  useEffect(() => {
    if (saved) return;
    const h = setTimeout(() => void api.companyUpdate(id, { notes: v }).then(() => setSaved(true)), 600);
    return () => clearTimeout(h);
  }, [v, saved, id]);
  return (
    <label className="field notes">
      <span>
        {t("Your notes")} <span className="muted small">{saved ? t("Saved") : t("Saving…")}</span>
      </span>
      <textarea rows={3} value={v} onChange={(e) => (setV(e.target.value), setSaved(false))} placeholder={t("Who you spoke to, what they said…")} />
    </label>
  );
}

function shortUrl(u: string) {
  return u.replace(/^https?:\/\/(www\.)?/, "").replace(/\/$/, "").slice(0, 60);
}
