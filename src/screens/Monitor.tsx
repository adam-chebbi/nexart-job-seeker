import { useEffect, useState } from "react";
import { api, type Task } from "../backend";
import { Alert, EmptyState, Icon, PageHead, Pill, Progress, toast } from "../design/kit";
import { fmtDate, t, tn } from "../i18n";
import { running, useStore } from "../store";
import { ago } from "../ui/format";
import { useData } from "../ui/useData";

const STATUS_TONE = { running: "info", waiting: "warning", done: "success", failed: "error", cancelled: "neutral" } as const;
const STATUS_LABEL: Record<Task["status"], string> = { running: "Working", waiting: "Waiting", done: "Done", failed: "Failed", cancelled: "Stopped" };
const KIND_LABEL: Record<string, string> = { collect: "Collection", ai: "AI", classify: "Classification", email: "Email", browser: "Browser" };

/**
 * Everything the app does on its own, as it happens: what, why, which step,
 * with a stop button on each task and a live view of the automation browser.
 */
export function MonitorScreen() {
  const { tasks, paused, setPaused } = useStore();
  const [open, setOpen] = useState<number | null>(null);
  const live = running(tasks);
  const done = tasks.filter((x) => !live.includes(x));

  return (
    <div className="page page-wide">
      <PageHead
        title={t("Live activity")}
        lead={t("Every automatic task, with the reason it runs and each step it takes. Stop any task, or pause everything.")}
        actions={
          <>
            <button className={`btn ${paused ? "btn-primary" : ""}`} onClick={() => void setPaused(!paused)}>
              <Icon name={paused ? "play" : "pause"} /> {paused ? t("Resume automation") : t("Pause all automation")}
            </button>
            {live.length > 0 && (
              <button className="btn btn-danger" onClick={() => void api.activityCancel(null)}>
                <Icon name="stop" /> {t("Stop all tasks")}
              </button>
            )}
          </>
        }
      />
      {paused && <Alert tone="warning">{t("Automation is paused. Nothing is collected or sent until you resume.")}</Alert>}
      <div className="monitor">
        <section aria-labelledby="h-now" className="monitor-tasks">
          <h2 id="h-now" className="section-h">
            {t("Now")} <span className="muted">· {tn(live.length, "{n} task", "{n} tasks")}</span>
          </h2>
          {live.length === 0 && <EmptyState icon={<Icon name="activity" size={28} />} title={t("Nothing running")} body={t("Scheduled sources start on their own. You can also run one now from the Source manager.")} />}
          <ul className="task-list">
            {live.map((x) => (
              <TaskRow key={x.id} task={x} open={open === x.id || live.length === 1} onToggle={() => setOpen(open === x.id ? null : x.id)} />
            ))}
          </ul>
          <div className="row-between">
            <h2 className="section-h">{t("Earlier")}</h2>
            {done.length > 0 && (
              <button className="btn btn-ghost btn-small" onClick={() => void api.activityClear().then(() => useStore.setState({ tasks: live }))}>
                {t("Clear the list")}
              </button>
            )}
          </div>
          <ul className="task-list">
            {done.slice(0, 60).map((x) => (
              <TaskRow key={x.id} task={x} open={open === x.id} onToggle={() => setOpen(open === x.id ? null : x.id)} />
            ))}
          </ul>
        </section>
        <BrowserPanel />
      </div>
    </div>
  );
}

function TaskRow({ task, open, onToggle }: { task: Task; open: boolean; onToggle(): void }) {
  const active = task.status === "running" || task.status === "waiting";
  return (
    <li className={`task ${active ? "task-live" : ""}`}>
      <div className="task-head">
        <button className="task-title" onClick={onToggle} aria-expanded={open}>
          <Icon name={open ? "down" : "next"} size={14} />
          <span className="truncate">{task.title}</span>
        </button>
        <Pill tone={STATUS_TONE[task.status]}>{t(STATUS_LABEL[task.status])}</Pill>
        <span className="muted small" title={fmtDate(task.started, { dateStyle: "short", timeStyle: "medium" })}>
          {t(KIND_LABEL[task.kind] ?? "Task")} · {ago(task.started)}
        </span>
        {active && (
          <button className="btn btn-ghost btn-small" onClick={() => void api.activityCancel(task.id)} aria-label={t("Stop this task")}>
            <Icon name="stop" size={14} /> {t("Stop")}
          </button>
        )}
      </div>
      <p className="task-step">
        {task.step}
        {task.result && !active ? ` — ${task.result}` : ""}
      </p>
      {active && task.progress != null && <Progress value={task.progress * 100} label={t("Progress")} tone="neutral" />}
      {open && (
        <div className="task-detail">
          <p>
            <strong>{t("Why")}:</strong> {task.why}
          </p>
          {task.tokens > 0 && <p className="muted small">{t("{n} AI tokens used", { n: task.tokens })}</p>}
          {task.log.length > 0 && (
            <ol className="task-log">
              {task.log.slice(-40).map((l, i) => (
                <li key={i}>{l}</li>
              ))}
            </ol>
          )}
        </div>
      )}
    </li>
  );
}

/** The automation browser: what it sees, live; open it on screen to take over. */
function BrowserPanel() {
  const frame = useStore((s) => s.frame);
  const { data: status, reload } = useData(() => api.browserStatus());
  const [watch, setWatch] = useState(false);
  const [url, setUrl] = useState("");
  const [capturing, setCapturing] = useState(false);
  useEffect(() => {
    void api.browserWatch(watch);
    return () => void api.browserWatch(false);
  }, [watch]);

  const capture = async () => {
    setCapturing(true);
    try {
      const c = await api.browserCapture();
      if (!c.items.length && !c.emails.length) return toast(t("No company details found on this page."), "info");
      const r = await api.captureSave(c.url, c.items);
      toast(t("Saved from the page: {n} records, {e} emails seen.", { n: r.found, e: c.emails.length }), "success");
    } catch (e) {
      toast((e as Error).message, "error");
    } finally {
      setCapturing(false);
    }
  };

  return (
    <section className="panel browser-panel" aria-labelledby="h-browser">
      <div className="panel-head">
        <h2 id="h-browser" className="section-h">
          <Icon name="browser" /> {t("Automation browser")}
        </h2>
        <label className="switch">
          <input type="checkbox" checked={watch} onChange={(e) => setWatch(e.target.checked)} />
          <span>{t("Live view")}</span>
        </label>
      </div>
      {!status?.found ? (
        <Alert tone="info">{t("No Chrome, Edge or Brave was found. Pages that need a browser are skipped; everything else works.")}</Alert>
      ) : (
        <p className="muted small">
          {status.running ? t("Running · {url}", { url: status.url ?? "—" }) : t("Closed. It opens by itself when a source needs it, with its own profile (never your personal browser).")}
        </p>
      )}
      <div className="browser-frame" aria-live="off">
        {frame ? (
          <figure>
            <img src={frame.image} alt={t("What the automation browser shows: {title}", { title: frame.title })} />
            <figcaption className="small">
              <span className="truncate">{frame.step} · {frame.url}</span>
              <span className="muted">{ago(frame.at)}</span>
            </figcaption>
          </figure>
        ) : (
          <EmptyState title={t("No picture yet")} body={t("Turn on Live view, or wait for a task that uses the browser.")} />
        )}
      </div>
      <form
        className="browser-open"
        onSubmit={(e) => {
          e.preventDefault();
          if (url.trim()) void api.browserOpen(url.trim(), true).then(reload).catch((x: Error) => toast(x.message, "error"));
        }}
      >
        <input className="input" placeholder="https://…" value={url} onChange={(e) => setUrl(e.target.value)} aria-label={t("Address to open")} />
        <button className="btn" type="submit">{t("Open")}</button>
      </form>
      <div className="row-gap">
        <button className="btn btn-small" disabled={!status?.running} onClick={() => void api.browserShow().then(reload)} title={t("Bring the window to the front so you can click, sign in or solve a check yourself.")}>
          <Icon name="hand" size={14} /> {t("Take over")}
        </button>
        <button className={`btn btn-small ${capturing ? "is-loading" : ""}`} disabled={!status?.running || capturing} onClick={() => void capture()} title={t("Reads structured company and job data from the open page, if robots.txt allows it.")}>
          <Icon name="download" size={14} /> {t("Capture this page")}
        </button>
        <button className="btn btn-small btn-ghost" disabled={!status?.running} onClick={() => void api.browserClose().then(reload)}>
          {t("Close browser")}
        </button>
      </div>
      <p className="caption">{t("LinkedIn, Indeed, Glassdoor, Facebook and Instagram are never read automatically. Open them yourself from the assisted links.")}</p>
    </section>
  );
}
