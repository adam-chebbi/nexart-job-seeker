import { api } from "../backend";
import { BarChart } from "../design/chart";
import { Alert, EmptyState, Icon, PageHead, Skeleton, Stat } from "../design/kit";
import { sectorLabel } from "../domain/sectors";
import { fmtDate, t, tn } from "../i18n";
import { useStore } from "../store";
import { num } from "../ui/format";
import { useData } from "../ui/useData";

/** The morning view: what is new, what needs you, how the search is going. */
export function TodayScreen() {
  const { go, profile, ai } = useStore();
  const { data: o, error } = useData(() => api.overview());
  const { data: sources } = useData(() => api.sourcesList());
  const { data: sender } = useData(() => api.senderGet());
  const name = profile.fullName.split(" ")[0];
  const enabled = sources?.filter((s) => s.enabled).length ?? 0;
  const noAi = ai && ai.chain.length === 0 && !Object.values(ai.keys).some(Boolean);

  return (
    <div className="page page-wide">
      <PageHead
        title={name ? t("Hello {name}", { name }) : t("Overview")}
        lead={t("What was found, what needs you, and how your applications are going. Every number comes from sources you can open.")}
        actions={
          <button className="btn" onClick={() => go("companies")}>
            <Icon name="map" /> {t("Open the map")}
          </button>
        }
      />
      {error && <Alert tone="error">{error}</Alert>}
      {!o ? (
        <Skeleton rows={4} />
      ) : (
        <>
          <div className="needs-row">
            {o.toReview > 0 && (
              <Alert tone="accent" title={tn(o.toReview, "{n} application draft waits for your review", "{n} application drafts wait for your review")} action={<button className="btn btn-small" onClick={() => go("outreach")}>{t("Review")}</button>}>
                {t("Nothing is sent before you approve it.")}
              </Alert>
            )}
            {!sender?.account && (
              <Alert tone="info" title={t("Email is not connected")} action={<button className="btn btn-small" onClick={() => go("settings", "email")}>{t("Connect")}</button>}>
                {t("Connect your mailbox with an app password to send applications and see replies.")}
              </Alert>
            )}
            {noAi && (
              <Alert tone="info" title={t("No AI connected (optional)")} action={<button className="btn btn-small" onClick={() => go("settings", "ai")}>{t("Connect a free AI")}</button>}>
                {t("Everything works without AI. A free provider adds sector guesses and tailored paragraphs.")}
              </Alert>
            )}
            {enabled === 0 && (
              <Alert tone="warning" title={t("No source is turned on")} action={<button className="btn btn-small" onClick={() => go("sources")}>{t("Choose sources")}</button>}>
                {t("Turn on at least one source to start collecting companies.")}
              </Alert>
            )}
          </div>

          <section aria-labelledby="h-found">
            <h2 id="h-found" className="section-h">{t("Found for you")}</h2>
            <div className="stats">
              <Stat label={t("Companies")} value={num(o.companies)} note={t("{n} hiring now", { n: num(o.hiring) })} />
              <Stat label={t("With an HR email")} value={num(o.withHrEmail)} note={t("{n} with any email", { n: num(o.withEmail) })} />
              <Stat label={t("Decision-makers")} value={num(o.executives)} note={t("{n} contacts in all", { n: num(o.contacts) })} />
              <Stat label={t("Job offers")} value={num(o.jobs)} note={t("{n} this week", { n: num(o.jobsWeek) })} />
              <Stat label={t("Tenders and news")} value={num(o.tenders + o.signals)} note={t("{n} changes this week", { n: num(o.changesWeek) })} />
            </div>
          </section>

          <section aria-labelledby="h-apps">
            <h2 id="h-apps" className="section-h">{t("Your applications")}</h2>
            <div className="stats">
              <Stat label={t("To review")} value={num(o.toReview)} needs={o.toReview > 0} />
              <Stat label={t("Queued to send")} value={num(o.queued)} note={sender ? t("{sent} of {cap} sent today", { sent: sender.sentToday, cap: sender.capToday }) : undefined} />
              <Stat label={t("Sent")} value={num(o.sent)} />
              <Stat label={t("Replies")} value={num(o.replied)} note={o.sent ? t("{p}% reply rate", { p: Math.round((o.replied / o.sent) * 100) }) : undefined} />
              <Stat label={t("Interviews")} value={num(o.interviews)} />
            </div>
          </section>

          <div className="two-col">
            <section className="panel">
              <div className="panel-head">
                <h2 className="section-h">{t("Sent per day")}</h2>
              </div>
              {o.sentByDay.length ? (
                <BarChart title={t("Applications sent per day")} format={(v) => num(v)} data={o.sentByDay.map(([d, v]) => ({ label: d.slice(8, 10), full: fmtDate(Date.parse(d)), value: v }))} />
              ) : (
                <EmptyState title={t("Nothing sent yet")} body={t("Approved applications are sent slowly, within your daily limit and sending hours.")} />
              )}
            </section>
            <section className="panel">
              <div className="panel-head">
                <h2 className="section-h">{t("Where the companies are")}</h2>
              </div>
              <Breakdown rows={o.bySector.map(([k, v]) => [sectorLabel(k === "" ? null : k), v])} empty={t("No company yet.")} />
              <Breakdown rows={o.byArea} empty="" />
            </section>
          </div>
        </>
      )}
    </div>
  );
}

function Breakdown({ rows, empty }: { rows: [string, number][]; empty: string }) {
  if (!rows.length) return empty ? <p className="muted">{empty}</p> : null;
  const max = Math.max(...rows.map((r) => r[1]));
  return (
    <ul className="breakdown">
      {rows.slice(0, 8).map(([k, v]) => (
        <li key={k}>
          <span className="truncate">{k || "—"}</span>
          <span className="breakdown-bar" style={{ ["--w" as string]: `${(v / max) * 100}%` }} aria-hidden />
          <span className="num">{num(v)}</span>
        </li>
      ))}
    </ul>
  );
}
