import { useState } from "react";
import { api, saveDialog, type Found, type Retention } from "../backend";
import { Alert, EmptyState, Field, FormGrid, Icon, PageHead, Pill, Skeleton, Tabs, confirmAction, toast } from "../design/kit";
import { fmtDate, t, tn } from "../i18n";
import { useData } from "../ui/useData";
import { PERMISSION_LABEL } from "./labels";

type Tab = "sources" | "retention" | "optouts" | "deletion" | "consents" | "audit";

/**
 * GDPR (France) and Tunisian law 2004-63 (INPDP): what is collected under
 * which permission, how long it is kept, who asked to be left alone, and a
 * log of everything done.
 */
export function ComplianceScreen() {
  const [tab, setTab] = useState<Tab>("sources");
  return (
    <div className="page page-wide">
      <PageHead title={t("Compliance center")} lead={t("You are responsible for the personal data you collect, even for a personal job search. This page keeps it lawful and respectful: clear sources, limited retention, opt-outs honoured forever.")} />
      <Tabs
        items={[
          { id: "sources", label: t("Source permissions") },
          { id: "retention", label: t("Retention") },
          { id: "optouts", label: t("Opt-outs") },
          { id: "deletion", label: t("Deletion requests") },
          { id: "consents", label: t("Consent records") },
          { id: "audit", label: t("Audit log") },
        ]}
        value={tab}
        onChange={(v) => setTab(v as Tab)}
        label={t("Compliance center")}
      />
      {tab === "sources" && <SourcesUse />}
      {tab === "retention" && <RetentionTab />}
      {tab === "optouts" && <OptOuts />}
      {tab === "deletion" && <Deletion />}
      {tab === "consents" && <Consents />}
      {tab === "audit" && <Audit />}
    </div>
  );
}

function SourcesUse() {
  const { data } = useData(() => api.complianceSources());
  if (!data) return <Skeleton rows={6} />;
  return (
    <div className="table-wrap">
      <table className="table table-compact">
        <thead>
          <tr>
            <th>{t("Source")}</th>
            <th>{t("Permission")}</th>
            <th>{t("License or terms")}</th>
            <th>{t("Facts stored")}</th>
            <th>{t("Kept")}</th>
            <th>{t("State")}</th>
          </tr>
        </thead>
        <tbody>
          {data.map((s) => (
            <tr key={s.id}>
              <td>{s.name}</td>
              <td className="small">{t(PERMISSION_LABEL[s.permission] ?? s.permission)}</td>
              <td className="small">{s.license}</td>
              <td className="num">{s.facts.toLocaleString()}</td>
              <td className="small">{s.retentionDays ? t("{n} days", { n: s.retentionDays }) : t("Retention rules")}</td>
              <td>{s.enabled ? <Pill tone="success">{t("On")}</Pill> : <Pill>{t("Off")}</Pill>}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

function RetentionTab() {
  const { data, reload } = useData(() => api.retentionGet());
  const [v, setV] = useState<Retention | null>(null);
  const r = v ?? data;
  if (!r) return <Skeleton rows={3} />;
  const save = async () => {
    await api.retentionSave(r);
    toast(t("Retention saved"), "success");
    setV(null);
    reload();
  };
  const runNow = async () => {
    const rep = await api.retentionRun();
    toast(t("Deleted: {c} contacts, {s} news, {co} companies, {l} facts past their source limit.", { c: rep.contacts, s: rep.signals, co: rep.companies, l: rep.sourceLimited }), "success");
    reload();
  };
  return (
    <div className="settings-block">
      <p>{t("Data you never used is deleted automatically, once a day. Companies you applied to and their messages are kept for your history.")}</p>
      <FormGrid>
        <Field label={t("Contacts never written to (months)")}>
          <input type="number" min={1} max={60} value={r.contactsMonths} onChange={(e) => setV({ ...r, contactsMonths: Number(e.target.value) })} />
        </Field>
        <Field label={t("News and signals (months)")}>
          <input type="number" min={1} max={60} value={r.signalsMonths} onChange={(e) => setV({ ...r, signalsMonths: Number(e.target.value) })} />
        </Field>
        <Field label={t("Untouched companies (months)")}>
          <input type="number" min={1} max={120} value={r.companiesMonths} onChange={(e) => setV({ ...r, companiesMonths: Number(e.target.value) })} />
        </Field>
      </FormGrid>
      <p className="muted small">{r.lastRun ? t("Last clean-up: {when}", { when: fmtDate(r.lastRun, { dateStyle: "medium", timeStyle: "short" }) }) : t("No clean-up yet.")}</p>
      <div className="row-gap">
        <button className="btn btn-primary" disabled={!v} onClick={() => void save()}>
          {t("Save")}
        </button>
        <button className="btn" onClick={() => void runNow()}>
          {t("Clean up now")}
        </button>
      </div>
    </div>
  );
}

function OptOuts() {
  const { data, reload } = useData(() => api.optoutsList());
  const [value, setValue] = useState("");
  const add = async () => {
    try {
      await api.optoutAdd(value.trim(), "Added by hand");
      setValue("");
      reload();
      toast(t("Added. Pending messages to this address were cancelled."), "success");
    } catch (e) {
      toast((e as Error).message, "error");
    }
  };
  return (
    <>
      <p>{t("Addresses and domains here are never contacted again. Replies saying “no thanks” or “non merci” are added by themselves. Entries cannot be removed: a refusal is permanent.")}</p>
      <form className="row-gap" onSubmit={(e) => (e.preventDefault(), void add())}>
        <input value={value} onChange={(e) => setValue(e.target.value)} placeholder={t("email@company.com or company.com")} aria-label={t("Email or domain")} />
        <button className="btn" disabled={!value.trim()}>
          {t("Add")}
        </button>
      </form>
      {!data ? (
        <Skeleton rows={3} />
      ) : data.length === 0 ? (
        <EmptyState title={t("No opt-out yet")} />
      ) : (
        <div className="table-wrap">
          <table className="table table-compact">
            <thead>
              <tr>
                <th>{t("Address or domain")}</th>
                <th>{t("Since")}</th>
                <th>{t("Reason")}</th>
              </tr>
            </thead>
            <tbody>
              {data.map((o) => (
                <tr key={o.value}>
                  <td>{o.value}</td>
                  <td className="small">{fmtDate(o.at)}</td>
                  <td className="small">{o.reason}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </>
  );
}

function Deletion() {
  const [subject, setSubject] = useState("");
  const [found, setFound] = useState<Found | null>(null);
  const { data: requests, reload } = useData(() => api.deletionRequests());
  const find = async () => setFound(await api.deletionFind(subject.trim()));
  const exportData = async () => {
    const path = await saveDialog(`data-${subject.trim().replace(/[^a-z0-9]+/gi, "-")}.json`, "json");
    if (path) {
      await api.personalExport(subject.trim(), path);
      toast(t("Export saved. Send it to the person who asked."), "success");
    }
  };
  const execute = async () => {
    if (!found) return;
    const ok = await confirmAction({
      title: t("Delete this person's data?"),
      body: t("Their contacts, messages and the facts that name them are deleted. Their address joins the opt-out list so they are never contacted again."),
      details: found.contacts.map((c) => `${c[1] || "—"} · ${c[2]} · ${c[3]}`),
      confirm: t("Delete"),
      tone: "danger",
    });
    if (!ok) return;
    const r = await api.deletionExecute(subject.trim());
    toast(r, "success");
    setFound(null);
    setSubject("");
    reload();
  };
  return (
    <>
      <p>{t("When someone asks what you hold about them, or asks you to delete it, search by their email or name. Answer within one month.")}</p>
      <form className="row-gap" onSubmit={(e) => (e.preventDefault(), void find())}>
        <input value={subject} onChange={(e) => setSubject(e.target.value)} placeholder={t("Email or full name")} aria-label={t("Email or full name")} />
        <button className="btn" disabled={subject.trim().length < 3}>
          {t("Find")}
        </button>
      </form>
      {found && (
        <section className="panel">
          <p>{t("{c} contact records and {m} messages found.", { c: found.contacts.length, m: found.messages })}</p>
          <ul className="plain-list small">
            {found.contacts.map((c) => (
              <li key={c[0]}>
                {c[1] || "—"} · {c[2]} · <span className="muted">{c[3]}</span>
              </li>
            ))}
          </ul>
          <div className="row-gap">
            <button className="btn" onClick={() => void exportData()}>
              <Icon name="download" /> {t("Export their data (access request)")}
            </button>
            <button className="btn btn-danger" disabled={!found.contacts.length && !found.messages} onClick={() => void execute()}>
              <Icon name="delete" /> {t("Delete their data")}
            </button>
          </div>
        </section>
      )}
      <h3 className="section-h">{t("Requests handled")}</h3>
      {!requests?.length ? (
        <p className="muted">{t("None yet.")}</p>
      ) : (
        <ul className="plain-list small">
          {requests.map((r) => (
            <li key={r.id}>
              {fmtDate(r.at)} · <strong>{r.subject}</strong> · {r.status} {r.result && <span className="muted">— {r.result}</span>}
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

function Consents() {
  const { data } = useData(() => api.consentsList());
  if (!data) return <Skeleton rows={3} />;
  if (!data.length) return <EmptyState title={t("No consent recorded")} />;
  return (
    <ul className="plain-list">
      {data.map((c) => (
        <li key={c.id}>
          <Pill tone={c.granted ? "success" : "neutral"}>{c.granted ? t("Given") : t("Withdrawn")}</Pill> <strong>{c.kind}</strong> · <span className="muted small">{fmtDate(c.at, { dateStyle: "medium", timeStyle: "short" })}</span>
          <div className="small muted">{c.text}</div>
        </li>
      ))}
    </ul>
  );
}

function Audit() {
  const { data } = useData(() => api.auditList());
  if (!data) return <Skeleton rows={6} />;
  return (
    <>
      <Alert tone="info">{tn(data.length, "{n} recorded action. Everything the app or you did that touches data is listed here.", "{n} recorded actions. Everything the app or you did that touches data is listed here.")}</Alert>
      <div className="table-wrap">
        <table className="table table-compact">
          <thead>
            <tr>
              <th>{t("When")}</th>
              <th>{t("Who")}</th>
              <th>{t("Action")}</th>
              <th>{t("Detail")}</th>
            </tr>
          </thead>
          <tbody>
            {data.map((a) => (
              <tr key={a.id}>
                <td className="small">{fmtDate(a.at, { dateStyle: "short", timeStyle: "medium" })}</td>
                <td className="small">{a.actor === "user" ? t("You") : t("The app")}</td>
                <td className="small">
                  <code>{a.action}</code>
                </td>
                <td className="small truncate">{a.detail}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </>
  );
}
