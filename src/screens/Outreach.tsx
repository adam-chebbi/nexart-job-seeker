import { useEffect, useMemo, useState } from "react";
import { api, type Campaign, type Message, type SendSettings } from "../backend";
import { Alert, EmptyState, Field, FormGrid, Icon, Modal, PageHead, Pill, Skeleton, Tabs, confirmAction, toast } from "../design/kit";
import { TEMPLATE_VARS, starterCampaign } from "../domain/templates";
import { fmtDate, getLang, t, tn } from "../i18n";
import { useStore } from "../store";
import { ago, clockToMinutes, minutesToClock } from "../ui/format";
import { useData } from "../ui/useData";
import { MESSAGE_STATUS } from "./labels";

type Tab = "review" | "queue" | "sent" | "campaigns" | "sending";

/**
 * Spontaneous applications, the careful way: drafts written from facts,
 * reviewed by you, sent slowly from your own mailbox, replies tracked.
 */
export function OutreachScreen() {
  const { arg, go } = useStore();
  const [tab, setTab] = useState<Tab>("review");
  const [prepare, setPrepare] = useState<{ companies: number[]; jobs: number[] } | null>(null);
  const { data: sender, reload: reloadSender } = useData(() => api.senderGet());
  const { data: counts } = useData(() => api.overview());

  useEffect(() => {
    if (!arg) return;
    const [kind, list] = arg.split(":");
    const ids = (list ?? "").split(",").map(Number).filter(Boolean);
    if (ids.length) setPrepare({ companies: kind === "companies" ? ids : [], jobs: kind === "jobs" ? ids : [] });
    go("outreach", null);
  }, [arg, go]);

  return (
    <div className="page page-wide">
      <PageHead
        title={t("Applications")}
        lead={t("Mostly spontaneous applications. Each draft says why this company; you review, approve, and the app sends slowly from your mailbox within your limits.")}
        actions={
          <button className="btn btn-primary" onClick={() => go("companies")}>
            <Icon name="plus" /> {t("Choose companies")}
          </button>
        }
      />
      {sender && !sender.account && (
        <Alert tone="warning" title={t("Email is not connected")} action={<button className="btn btn-small" onClick={() => go("settings", "email")}>{t("Connect")}</button>}>
          {t("You can prepare and review drafts now; sending starts once your mailbox is connected.")}
        </Alert>
      )}
      {sender?.account && !sender.settings.enabled && (
        <Alert tone="info" title={t("Sending is off")} action={<button className="btn btn-small" onClick={() => setTab("sending")}>{t("Sending settings")}</button>}>
          {t("Approved applications wait in the queue until you turn sending on.")}
        </Alert>
      )}
      <Tabs
        items={[
          { id: "review", label: t("To review"), count: counts?.toReview, tone: "needs" },
          { id: "queue", label: t("Queue"), count: counts?.queued, tone: "quiet" },
          { id: "sent", label: t("Sent and replies") },
          { id: "campaigns", label: t("Templates") },
          { id: "sending", label: t("Sending settings") },
        ]}
        value={tab}
        onChange={(v) => setTab(v as Tab)}
        label={t("Applications")}
      />
      {tab === "review" && <Review />}
      {tab === "queue" && <Queue status="approved" />}
      {tab === "sent" && <Queue status="sent" />}
      {tab === "campaigns" && <Campaigns />}
      {tab === "sending" && sender && <Sending initial={sender.settings} state={sender} onSaved={reloadSender} />}
      {prepare && (
        <Prepare
          {...prepare}
          onClose={() => setPrepare(null)}
          onDone={() => {
            setPrepare(null);
            setTab("review");
          }}
        />
      )}
    </div>
  );
}

/** Choose a template, then drafts are written for each company. */
function Prepare({ companies, jobs, onClose, onDone }: { companies: number[]; jobs: number[]; onClose(): void; onDone(): void }) {
  const { data: campaigns, reload } = useData(() => api.campaignsList());
  const [id, setId] = useState<number | null>(null);
  const [busy, setBusy] = useState(false);
  const [report, setReport] = useState<{ created: number; skipped: [string, string][] } | null>(null);
  useEffect(() => {
    if (campaigns && id == null && campaigns[0]) setId(campaigns[0].id);
  }, [campaigns, id]);
  const createStarter = async () => {
    const lang = getLang();
    const newId = await api.campaignSave(starterCampaign(lang, lang === "fr" ? "Candidature spontanée" : "Spontaneous application"));
    reload();
    setId(newId);
  };
  const run = async () => {
    if (id == null) return;
    setBusy(true);
    try {
      setReport(await api.campaignDraft(id, companies, jobs));
      useStore.getState().bump();
    } catch (e) {
      toast((e as Error).message, "error");
    } finally {
      setBusy(false);
    }
  };
  const n = companies.length + jobs.length;
  return (
    <Modal
      title={tn(n, "Prepare {n} application", "Prepare {n} applications")}
      onClose={onClose}
      foot={
        report ? (
          <button className="btn btn-primary" onClick={onDone}>
            {t("Review the drafts")}
          </button>
        ) : (
          <>
            <button className="btn btn-ghost" onClick={onClose}>
              {t("Cancel")}
            </button>
            <button className={`btn btn-primary ${busy ? "is-loading" : ""}`} disabled={id == null || busy} onClick={() => void run()}>
              {t("Write the drafts")}
            </button>
          </>
        )
      }
    >
      {report ? (
        <>
          <Alert tone="success">{tn(report.created, "{n} draft ready for review.", "{n} drafts ready for review.")}</Alert>
          {report.skipped.length > 0 && (
            <>
              <h3 className="section-h">{tn(report.skipped.length, "{n} skipped, and why", "{n} skipped, and why")}</h3>
              <ul className="plain-list small">
                {report.skipped.map(([who, why], i) => (
                  <li key={i}>
                    <strong>{who}</strong> — {why}
                  </li>
                ))}
              </ul>
            </>
          )}
        </>
      ) : !campaigns ? (
        <Skeleton rows={2} />
      ) : campaigns.length === 0 ? (
        <EmptyState title={t("No template yet")} body={t("Start from a short, respectful template you can edit.")} action={<button className="btn btn-primary" onClick={() => void createStarter()}>{t("Create a template")}</button>} />
      ) : (
        <>
          <div className="choice-stack" role="radiogroup" aria-label={t("Template")}>
            {campaigns.map((c) => (
              <button key={c.id} className="choice" role="radio" aria-checked={id === c.id} aria-pressed={id === c.id} onClick={() => setId(c.id)}>
                <strong>{c.name}</strong>
                <span className="muted small">
                  {c.lang.toUpperCase()} · {c.personalize === "ai" ? t("AI paragraph per company") : t("Rules only, no AI")} · {c.subject}
                </span>
              </button>
            ))}
          </div>
          <p className="caption">{t("Companies already contacted in the last 90 days, opted-out addresses and companies without a usable email are skipped, with the reason shown.")}</p>
        </>
      )}
    </Modal>
  );
}

function Review() {
  const { data: drafts, reload } = useData(() => api.messagesList("draft", null));
  const [sel, setSel] = useState<Set<number>>(new Set());
  const [current, setCurrent] = useState<number | null>(null);
  const list = drafts ?? [];
  const cur = list.find((m) => m.id === current) ?? list[0];

  const setStatus = async (ids: number[], status: string) => {
    const n = await api.messagesSetStatus(ids, status);
    toast(status === "approved" ? tn(n, "{n} approved and queued", "{n} approved and queued") : tn(n, "{n} skipped", "{n} skipped"), "success");
    setSel(new Set());
    reload();
    useStore.getState().bump();
  };
  const approveSelected = async () => {
    const ids = [...sel];
    const ok = await confirmAction({ title: tn(ids.length, "Approve {n} application?", "Approve {n} applications?"), body: t("They join the queue and are sent one by one, within your daily limit and sending hours. You can still remove them from the queue."), confirm: t("Approve") });
    if (ok) await setStatus(ids, "approved");
  };

  if (!drafts) return <Skeleton rows={6} />;
  if (!list.length) return <EmptyState icon={<Icon name="approvals" size={28} />} title={t("Nothing to review")} body={t("Select companies in the list or on the map, then “Prepare applications”.")} />;
  return (
    <div className="review">
      <div className="review-list">
        <div className="row-between">
          <label className="check">
            <input type="checkbox" checked={sel.size === list.length} onChange={() => setSel(sel.size === list.length ? new Set() : new Set(list.map((m) => m.id)))} /> {t("Select all")}
          </label>
          {sel.size > 0 && (
            <span className="row-gap">
              <button className="btn btn-small btn-primary" onClick={() => void approveSelected()}>
                {t("Approve {n}", { n: sel.size })}
              </button>
              <button className="btn btn-small btn-ghost" onClick={() => void setStatus([...sel], "skipped")}>
                {t("Skip")}
              </button>
            </span>
          )}
        </div>
        <ul role="listbox" aria-label={t("Drafts")}>
          {list.map((m) => (
            <li key={m.id} role="option" aria-selected={cur?.id === m.id} className={cur?.id === m.id ? "on" : ""} onClick={() => setCurrent(m.id)}>
              <input
                type="checkbox"
                checked={sel.has(m.id)}
                onClick={(e) => e.stopPropagation()}
                onChange={() => {
                  const s = new Set(sel);
                  if (s.has(m.id)) s.delete(m.id);
                  else s.add(m.id);
                  setSel(s);
                }}
                aria-label={t("Select {name}", { name: m.companyName })}
              />
              <div className="min0">
                <div className="truncate">
                  <strong>{m.companyName}</strong> {m.kind === "followup" && <Pill>{t("Follow-up")}</Pill>}
                </div>
                <div className="muted small truncate">
                  {m.toName ? `${m.toName} · ` : ""}
                  {m.toEmail}
                </div>
              </div>
            </li>
          ))}
        </ul>
      </div>
      {cur && <Editor key={cur.id} m={cur} onApprove={() => void setStatus([cur.id], "approved")} onSkip={() => void setStatus([cur.id], "skipped")} onSaved={reload} />}
    </div>
  );
}

function Editor({ m, onApprove, onSkip, onSaved }: { m: Message; onApprove(): void; onSkip(): void; onSaved(): void }) {
  const [subject, setSubject] = useState(m.subject);
  const [body, setBody] = useState(m.body);
  const openCompany = useStore((s) => s.openCompany);
  const dirty = subject !== m.subject || body !== m.body;
  const save = async () => {
    await api.messageUpdate(m.id, subject, body);
    toast(t("Draft saved"), "success");
    onSaved();
  };
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key === "s") {
        e.preventDefault();
        void save();
      }
      if ((e.ctrlKey || e.metaKey) && e.key === "Enter") {
        e.preventDefault();
        void (dirty ? save() : Promise.resolve()).then(onApprove);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });
  const words = body.trim().split(/\s+/).length;
  return (
    <section className="editor panel" aria-label={t("Draft")}>
      <div className="row-between">
        <div className="small">
          {t("To")}: <strong>{m.toName ? `${m.toName} <${m.toEmail}>` : m.toEmail}</strong>
          {m.companyId && (
            <button className="link" onClick={() => openCompany(m.companyId!)}>
              {" "}
              · {t("Open the company")}
            </button>
          )}
        </div>
        <span className="muted small">{ago(m.created)}</span>
      </div>
      {m.reason && (
        <p className="why-line small">
          <Icon name="info" size={14} /> {m.reason}
        </p>
      )}
      <label className="field">
        <span>{t("Subject")}</span>
        <input value={subject} onChange={(e) => setSubject(e.target.value)} />
      </label>
      <label className="field">
        <span>
          {t("Message")} <span className={`muted small ${words > 220 ? "warn-text" : ""}`}>{t("{n} words", { n: words })}{words > 220 ? ` · ${t("Shorter is read more often")}` : ""}</span>
        </span>
        <textarea rows={16} value={body} onChange={(e) => setBody(e.target.value)} spellCheck />
      </label>
      <div className="row-between">
        <span className="caption">{t("Ctrl+S saves · Ctrl+Enter approves")}</span>
        <div className="row-gap">
          <button className="btn btn-ghost" onClick={onSkip}>
            {t("Skip")}
          </button>
          <button className="btn" disabled={!dirty} onClick={() => void save()}>
            {t("Save")}
          </button>
          <button className="btn btn-primary" onClick={() => void (dirty ? save() : Promise.resolve()).then(onApprove)}>
            <Icon name="check" /> {t("Approve")}
          </button>
        </div>
      </div>
    </section>
  );
}

function Queue({ status }: { status: "approved" | "sent" }) {
  const { data, reload } = useData(() => (status === "sent" ? Promise.all([api.messagesList("sent", null), api.messagesList("replied", null), api.messagesList("bounced", null), api.messagesList("failed", null)]).then((a) => a.flat().sort((x, y) => (y.sentAt ?? y.created) - (x.sentAt ?? x.created))) : api.messagesList("approved", null)), [status]);
  const openCompany = useStore((s) => s.openCompany);
  const [checking, setChecking] = useState(false);
  if (!data) return <Skeleton rows={6} />;
  return (
    <>
      {status === "sent" && (
        <div className="row-between">
          <span className="muted">{t("Replies are read from your inbox every 10 minutes. A reply stops follow-ups; “no thanks” adds the address to the opt-out list.")}</span>
          <button className={`btn btn-small ${checking ? "is-loading" : ""}`} onClick={() => (setChecking(true), void api.mailCheckNow().finally(() => (setChecking(false), reload())))}>
            <Icon name="refresh" size={14} /> {t("Check the inbox now")}
          </button>
        </div>
      )}
      {data.length === 0 ? (
        <EmptyState title={status === "sent" ? t("Nothing sent yet") : t("The queue is empty")} body={status === "sent" ? undefined : t("Approved drafts wait here until their turn.")} />
      ) : (
        <div className="table-wrap">
          <table className="table table-compact">
            <thead>
              <tr>
                <th>{t("Company")}</th>
                <th>{t("To")}</th>
                <th>{t("Subject")}</th>
                <th>{t("Status")}</th>
                <th>{status === "sent" ? t("Sent") : t("Approved")}</th>
                {status === "approved" && (
                  <th>
                    <span className="sr-only">{t("Actions")}</span>
                  </th>
                )}
              </tr>
            </thead>
            <tbody>
              {data.map((m) => (
                <tr key={m.id}>
                  <td>
                    {m.companyId ? (
                      <button className="link" onClick={() => openCompany(m.companyId!)}>
                        {m.companyName}
                      </button>
                    ) : (
                      m.companyName
                    )}
                    {m.kind === "followup" && <Pill>{t("Follow-up")}</Pill>}
                  </td>
                  <td className="small">{m.toEmail}</td>
                  <td className="small truncate">{m.subject}</td>
                  <td>
                    <Pill tone={m.status === "replied" ? "success" : m.status === "bounced" || m.status === "failed" ? "error" : m.status === "approved" ? "info" : "neutral"}>{t(MESSAGE_STATUS[m.status] ?? m.status)}</Pill>
                    {m.error && <div className="small muted">{m.error}</div>}
                  </td>
                  <td className="small">{fmtDate(m.repliedAt ?? m.sentAt ?? m.created, { dateStyle: "short", timeStyle: "short" })}</td>
                  {status === "approved" && (
                    <td>
                      <button className="btn btn-small btn-ghost" onClick={() => void api.messagesSetStatus([m.id], "draft").then(() => (reload(), useStore.getState().bump()))}>
                        {t("Back to review")}
                      </button>
                    </td>
                  )}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </>
  );
}

function Campaigns() {
  const { data, reload } = useData(() => api.campaignsList());
  const [edit, setEdit] = useState<Campaign | null>(null);
  if (!data) return <Skeleton rows={4} />;
  return (
    <>
      <div className="row-gap">
        <button className="btn" onClick={() => setEdit(starterCampaign("fr", "Candidature spontanée"))}>
          <Icon name="plus" /> {t("French template")}
        </button>
        <button className="btn" onClick={() => setEdit(starterCampaign("en", "Spontaneous application"))}>
          <Icon name="plus" /> {t("English template")}
        </button>
      </div>
      {data.length === 0 ? (
        <EmptyState title={t("No template yet")} />
      ) : (
        <ul className="card-list">
          {data.map((c) => (
            <li key={c.id} className="card card-body">
              <div className="row-between">
                <strong>{c.name}</strong>
                <span className="row-gap">
                  <button className="btn btn-small" onClick={() => setEdit(c)}>
                    <Icon name="edit" size={14} /> {t("Edit")}
                  </button>
                  <button
                    className="btn btn-small btn-ghost"
                    onClick={async () => {
                      if (await confirmAction({ title: t("Delete “{name}”?", { name: c.name }), body: t("Drafts of this template are deleted too. Sent messages stay in the history."), confirm: t("Delete"), tone: "danger" })) {
                        await api.campaignDelete(c.id);
                        reload();
                      }
                    }}
                  >
                    <Icon name="delete" size={14} />
                  </button>
                </span>
              </div>
              <div className="muted small">
                {c.lang.toUpperCase()} · {c.subject}
              </div>
              <div className="row-gap small">
                {Object.entries(c.counts).map(([k, v]) => (
                  <Pill key={k}>
                    {t(MESSAGE_STATUS[k] ?? k)}: {v}
                  </Pill>
                ))}
              </div>
            </li>
          ))}
        </ul>
      )}
      {edit && <CampaignEditor c={edit} onClose={() => setEdit(null)} onSaved={() => (setEdit(null), reload())} />}
    </>
  );
}

function CampaignEditor({ c, onClose, onSaved }: { c: Campaign; onClose(): void; onSaved(): void }) {
  const [v, setV] = useState(c);
  const [focus, setFocus] = useState<"subject" | "body" | "followupBody">("body");
  const insert = (name: string) => setV((x) => ({ ...x, [focus]: `${x[focus]}{{${name}}}` }));
  const missing = useMemo(() => (v.body.includes("{{why}}") ? [] : [t("The {{why}} line is what makes each message specific. Keep it.")]), [v.body]);
  return (
    <Modal
      title={c.id ? t("Edit the template") : t("New template")}
      size="lg"
      onClose={onClose}
      foot={
        <>
          <button className="btn btn-ghost" onClick={onClose}>
            {t("Cancel")}
          </button>
          <button className="btn btn-primary" disabled={!v.name.trim() || !v.subject.trim() || !v.body.trim()} onClick={() => void api.campaignSave(v).then(onSaved)}>
            {t("Save")}
          </button>
        </>
      }
    >
      <FormGrid>
        <Field label={t("Name")}>
          <input value={v.name} onChange={(e) => setV({ ...v, name: e.target.value })} />
        </Field>
        <Field label={t("Language")}>
          <select value={v.lang} onChange={(e) => setV({ ...v, lang: e.target.value as "fr" | "en" })}>
            <option value="fr">Français</option>
            <option value="en">English</option>
          </select>
        </Field>
        <Field label={t("Subject")} wide>
          <input value={v.subject} onFocus={() => setFocus("subject")} onChange={(e) => setV({ ...v, subject: e.target.value })} />
        </Field>
        <Field label={t("Message")} wide hint={t("Click a field below to insert it where you are writing.")}>
          <textarea rows={12} value={v.body} onFocus={() => setFocus("body")} onChange={(e) => setV({ ...v, body: e.target.value })} />
        </Field>
      </FormGrid>
      <div className="chips" aria-label={t("Fields")}>
        {TEMPLATE_VARS.map((x) => (
          <button key={x} type="button" className="chip" onClick={() => insert(x)}>
            {`{{${x}}}`}
          </button>
        ))}
      </div>
      {missing.map((m) => (
        <Alert key={m} tone="warning">
          {m}
        </Alert>
      ))}
      <FormGrid>
        <Field label={t("Personal paragraph")} hint={t("Rules use the facts collected, at no cost. AI writes 2–3 specific sentences per company with your free provider.")}>
          <select value={v.personalize} onChange={(e) => setV({ ...v, personalize: e.target.value as Campaign["personalize"] })}>
            <option value="rules">{t("Rules only (no AI)")}</option>
            <option value="ai">{t("AI paragraph per company")}</option>
          </select>
        </Field>
        <Field label={t("Attach my CV")}>
          <label className="switch">
            <input type="checkbox" checked={v.attachCv} onChange={(e) => setV({ ...v, attachCv: e.target.checked })} />
            <span>{v.attachCv ? t("Yes") : t("No")}</span>
          </label>
        </Field>
        <Field label={t("Follow up after (days, 0 = never)")}>
          <input type="number" min={0} max={30} value={v.followupDays} onChange={(e) => setV({ ...v, followupDays: Number(e.target.value) })} />
        </Field>
        <Field label={t("Follow-up message")} wide hint={t("One polite reminder at most, in the same thread. Never sent if they replied.")}>
          <textarea rows={6} value={v.followupBody} onFocus={() => setFocus("followupBody")} onChange={(e) => setV({ ...v, followupBody: e.target.value })} />
        </Field>
      </FormGrid>
    </Modal>
  );
}

function Sending({ initial, state, onSaved }: { initial: SendSettings; state: { sentToday: number; capToday: number; inWindow: boolean; queued: number }; onSaved(): void }) {
  const [v, setV] = useState(initial);
  const save = async (next: SendSettings) => {
    setV(next);
    try {
      await api.senderSave(next);
      onSaved();
    } catch (e) {
      toast((e as Error).message, "error");
    }
  };
  const warm = initial.firstSentAt ? Math.max(0, 14 - Math.floor((Date.now() - initial.firstSentAt) / 864e5)) : 14;
  return (
    <div className="settings-block">
      <label className="switch switch-large">
        <input type="checkbox" checked={v.enabled} onChange={(e) => void save({ ...v, enabled: e.target.checked })} />
        <span>{v.enabled ? t("Sending is on") : t("Sending is off")}</span>
      </label>
      <p className="muted">
        {t("Today: {sent} of {cap} sent · {q} in the queue · {w}", { sent: state.sentToday, cap: state.capToday, q: state.queued, w: state.inWindow ? t("within sending hours") : t("outside sending hours") })}
        {v.nextAt && v.enabled ? ` · ${t("next around {time}", { time: fmtDate(v.nextAt, { timeStyle: "short" }) })}` : ""}
      </p>
      {warm > 0 && <Alert tone="info">{t("Warm-up: for the first 14 days the app sends at most 12 a day, so mail providers learn your address is a real person. {n} days left.", { n: warm })}</Alert>}
      <FormGrid>
        <Field label={t("Daily limit")} hint={t("Hard ceiling 60. 15–25 keeps replies personal and your address healthy.")}>
          <input type="number" min={1} max={60} value={v.dailyCap} onChange={(e) => setV({ ...v, dailyCap: Math.min(60, Math.max(1, Number(e.target.value))) })} onBlur={() => void save(v)} />
        </Field>
        <Field label={t("Pause between emails (minutes)")} hint={t("A random wait in this range, so sending looks like a person.")}>
          <span className="row-gap">
            <input type="number" min={1} max={60} value={Math.round(v.minGapS / 60)} onChange={(e) => setV({ ...v, minGapS: Number(e.target.value) * 60 })} onBlur={() => void save(v)} aria-label={t("Minimum")} />
            <span>–</span>
            <input type="number" min={2} max={120} value={Math.round(v.maxGapS / 60)} onChange={(e) => setV({ ...v, maxGapS: Number(e.target.value) * 60 })} onBlur={() => void save(v)} aria-label={t("Maximum")} />
          </span>
        </Field>
        <Field label={t("Sending hours")} hint={t("Recruiters read in office hours; nights and weekends look automated.")}>
          <span className="row-gap">
            <input type="time" value={minutesToClock(v.windowStart)} onChange={(e) => setV({ ...v, windowStart: clockToMinutes(e.target.value) })} onBlur={() => void save(v)} aria-label={t("From")} />
            <span>–</span>
            <input type="time" value={minutesToClock(v.windowEnd)} onChange={(e) => setV({ ...v, windowEnd: clockToMinutes(e.target.value) })} onBlur={() => void save(v)} aria-label={t("To")} />
          </span>
        </Field>
        <Field label={t("Days")}>
          <label className="check">
            <input type="checkbox" checked={v.weekdaysOnly} onChange={(e) => void save({ ...v, weekdaysOnly: e.target.checked })} /> {t("Weekdays only")}
          </label>
        </Field>
        <Field label={t("Follow-ups")} wide>
          <label className="check">
            <input type="checkbox" checked={v.autoFollowup} onChange={(e) => void save({ ...v, autoFollowup: e.target.checked })} /> {t("Queue follow-ups without asking me (otherwise they wait in “To review”)")}
          </label>
        </Field>
      </FormGrid>
    </div>
  );
}
