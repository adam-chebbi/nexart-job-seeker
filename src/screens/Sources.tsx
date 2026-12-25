import { useState } from "react";
import { api, openExternal, type NewSource, type Source } from "../backend";
import { Alert, EmptyState, Field, FormGrid, Icon, Modal, PageHead, Pill, Skeleton, Tabs, confirmAction, toast } from "../design/kit";
import { fmtDate, t, tn } from "../i18n";
import { useStore } from "../store";
import { ago } from "../ui/format";
import { useData } from "../ui/useData";
import { COLLECTS_LABEL, DISCOVERED_STATUS, PERMISSION_LABEL, RUN_STATUS, SCHEDULE_LABEL, SOURCE_KIND_LABEL } from "./labels";

type Tab = "sources" | "assisted" | "discovered" | "runs";

/** Every source, what it collects, under which permission, how often. */
export function SourcesScreen() {
  const { profile } = useStore();
  const [tab, setTab] = useState<Tab>("sources");
  const [pack, setPack] = useState<string>(profile.country || "TN");
  const [adding, setAdding] = useState(false);
  const { data: sources, reload, error } = useData(() => api.sourcesList());
  const list = (sources ?? []).filter((s) => s.pack === pack || s.pack === "ALL");
  return (
    <div className="page page-wide">
      <PageHead
        title={t("Source manager")}
        lead={t("Where data comes from. Official open data and APIs first, public pages only where robots.txt allows, and sites that forbid robots only as links you open yourself.")}
        actions={
          <button className="btn" onClick={() => setAdding(true)}>
            <Icon name="plus" /> {t("Add a website or feed")}
          </button>
        }
      />
      <div className="row-between">
        <Tabs
          items={[
            { id: "sources", label: t("Sources") },
            { id: "assisted", label: t("Assisted links") },
            { id: "discovered", label: t("Discovered") },
            { id: "runs", label: t("Run history") },
          ]}
          value={tab}
          onChange={(v) => setTab(v as Tab)}
          label={t("Source manager")}
        />
        <div className="chips" role="group" aria-label={t("Country pack")}>
          {["TN", "FR"].map((p) => (
            <button key={p} className="chip" aria-pressed={pack === p} onClick={() => setPack(p)}>
              {p === "TN" ? t("Tunisia pack") : t("France pack")}
            </button>
          ))}
        </div>
      </div>
      {error && <Alert tone="error">{error}</Alert>}
      {tab === "sources" && (!sources ? <Skeleton rows={6} /> : <SourceList list={list.filter((s) => s.kind !== "assisted")} reload={reload} />)}
      {tab === "assisted" && <Assisted list={list.filter((s) => s.kind === "assisted")} />}
      {tab === "discovered" && <Discovered />}
      {tab === "runs" && <Runs />}
      {adding && <AddSource pack={pack} onClose={() => setAdding(false)} onAdded={() => (setAdding(false), reload())} />}
    </div>
  );
}

function SourceList({ list, reload }: { list: Source[]; reload(): void }) {
  const { tasks, go } = useStore();
  const [keyFor, setKeyFor] = useState<Source | null>(null);
  const [engineFor, setEngineFor] = useState<Source | null>(null);
  const runningIds = new Set(tasks.filter((x) => x.status === "running" || x.status === "waiting").map((x) => x.title));
  const patch = async (s: Source, p: Parameters<typeof api.sourceUpdate>[1]) => {
    try {
      await api.sourceUpdate(s.id, p);
      reload();
    } catch (e) {
      toast((e as Error).message, "error");
    }
  };
  const run = async (s: Source) => {
    try {
      await api.sourceRun(s.id);
      toast(t("{name} started. Follow it in Live activity.", { name: s.name }), "info", { label: t("Watch"), run: () => go("monitor") });
    } catch (e) {
      toast((e as Error).message, "error");
    }
  };
  return (
    <ul className="source-cards">
      {list.map((s) => {
        const busy = [...runningIds].some((title) => title.includes(s.name));
        return (
          <li key={s.id} className={`card card-body source ${s.enabled ? "" : "off"}`}>
            <div className="source-head">
              <label className="switch">
                <input type="checkbox" checked={s.enabled} onChange={(e) => void patch(s, { enabled: e.target.checked })} disabled={s.needsKey && !s.hasKey && !s.enabled} aria-label={t("Turn on {name}", { name: s.name })} />
                <span className="sr-only">{s.enabled ? t("On") : t("Off")}</span>
              </label>
              <div className="min0">
                <h3 className="source-name">{s.name}</h3>
                <p className="small muted">{t(s.description)}</p>
              </div>
            </div>
            <div className="row-gap small">
              <Pill>{t(SOURCE_KIND_LABEL[s.kind] ?? s.kind)}</Pill>
              <Pill tone={s.permission === "open-license" || s.permission === "api-terms" ? "success" : "neutral"}>{t(PERMISSION_LABEL[s.permission] ?? s.permission)}</Pill>
              {s.retentionDays && <Pill tone="warning">{t("Kept {n} days", { n: s.retentionDays })}</Pill>}
              {s.collects.map((c) => (
                <span key={c} className="muted">
                  {t(COLLECTS_LABEL[c] ?? c)}
                </span>
              ))}
            </div>
            <div className="source-foot">
              <select value={s.schedule} onChange={(e) => void patch(s, { schedule: e.target.value })} aria-label={t("Schedule")}>
                {Object.entries(SCHEDULE_LABEL).map(([k, v]) => (
                  <option key={k} value={k}>
                    {t(v)}
                  </option>
                ))}
              </select>
              <span className="small muted">
                {s.lastRun ? t("Last run {when}", { when: ago(s.lastRun) }) : t("Never run")}
                {s.lastNote ? ` · ${s.lastNote}` : ""}
                {s.enabled && s.nextRun ? ` · ${t("next {when}", { when: fmtDate(s.nextRun, { dateStyle: "short", timeStyle: "short" }) })}` : ""}
              </span>
              <span className="row-gap">
                {s.needsKey && (
                  <button className="btn btn-small" onClick={() => setKeyFor(s)}>
                    <Icon name="key" size={14} /> {s.hasKey ? t("Change key") : t("Add your key")}
                  </button>
                )}
                {s.kind === "web-search" && (
                  <button className="btn btn-small" onClick={() => setEngineFor(s)}>
                    <Icon name="globe" size={14} /> {s.hasKey || s.config.instance ? t("Search engine") : t("Choose a free search engine")}
                  </button>
                )}
                {s.kind === "crawler" && (
                  <button className="btn btn-small" onClick={() => go("builder", s.id)}>
                    <Icon name="builder" size={14} /> {t("Rules")}
                  </button>
                )}
                <button className={`btn btn-small ${busy ? "is-loading" : ""}`} disabled={busy || s.kind === "import" || (s.needsKey && !s.hasKey) || (s.kind === "web-search" && !s.hasKey && !s.config.instance)} onClick={() => void run(s)}>
                  <Icon name="play" size={14} /> {t("Run now")}
                </button>
                {!s.builtin && (
                  <button
                    className="btn btn-small btn-ghost"
                    onClick={async () => {
                      if (await confirmAction({ title: t("Remove “{name}”?", { name: s.name }), body: t("Facts already collected stay, with their source recorded."), confirm: t("Remove"), tone: "danger" })) {
                        await api.sourceRemove(s.id);
                        reload();
                      }
                    }}
                    aria-label={t("Remove")}
                  >
                    <Icon name="delete" size={14} />
                  </button>
                )}
              </span>
            </div>
            {s.lastStatus === "error" && <Alert tone="error">{s.lastNote || t("The last run failed.")}</Alert>}
          </li>
        );
      })}
      {engineFor && <EngineDialog s={engineFor} onClose={() => setEngineFor(null)} onSaved={() => (setEngineFor(null), reload())} />}
      {keyFor && <KeyDialog s={keyFor} onClose={() => setKeyFor(null)} onSaved={() => (setKeyFor(null), reload())} />}
    </ul>
  );
}

const KEY_HELP: Record<string, string> = {
  "fr-france-travail": "Free: create an application on francetravail.io, subscribe it to “Offres d'emploi v2”, then paste “client_id:client_secret”.",
  "fr-places": "Google Places API (New) key from Google Cloud. Google offers a monthly free allowance; data is kept 30 days as Google requires.",
  "tn-places": "Google Places API (New) key from Google Cloud. Google offers a monthly free allowance; data is kept 30 days as Google requires.",
};

function KeyDialog({ s, onClose, onSaved }: { s: Source; onClose(): void; onSaved(): void }) {
  const [v, setV] = useState("");
  return (
    <Modal
      title={t("Key for {name}", { name: s.name })}
      size="sm"
      onClose={onClose}
      foot={
        <>
          <button className="btn btn-ghost" onClick={onClose}>
            {t("Cancel")}
          </button>
          <button className="btn btn-primary" disabled={!v.trim()} onClick={() => void api.sourceSetKey(s.id, v.trim()).then(onSaved).catch((e: Error) => toast(e.message, "error"))}>
            {t("Save in the system vault")}
          </button>
        </>
      }
    >
      {KEY_HELP[s.id] && <p>{t(KEY_HELP[s.id])}</p>}
      <Field label={t("Key")} hint={t("Stored in Windows Credential Manager, never in the database or in exports.")}>
        <input type="password" value={v} onChange={(e) => setV(e.target.value)} autoComplete="off" />
      </Field>
    </Modal>
  );
}

/** Web search engine: your own SearXNG (free) or Brave Search's free plan. */
function EngineDialog({ s, onClose, onSaved }: { s: Source; onClose(): void; onSaved(): void }) {
  const [instance, setInstance] = useState(String(s.config.instance ?? ""));
  const [key, setKey] = useState("");
  const save = async () => {
    try {
      const url = instance.trim().replace(/\/+$/, "");
      if (url && !/^https?:\/\//.test(url)) throw new Error(t("The address starts with http:// or https://"));
      await api.sourceUpdate(s.id, { config: { ...s.config, instance: url } });
      if (key.trim()) await api.sourceSetKey(s.id, key.trim());
      onSaved();
    } catch (e) {
      toast((e as Error).message, "error");
    }
  };
  return (
    <Modal
      title={t("Free search engine")}
      size="sm"
      onClose={onClose}
      foot={
        <>
          {s.hasKey && (
            <button className="btn btn-ghost" onClick={() => void api.sourceSetKey(s.id, "").then(onSaved)}>
              {t("Forget the Brave key")}
            </button>
          )}
          <button className="btn btn-ghost" onClick={onClose}>
            {t("Cancel")}
          </button>
          <button className="btn btn-primary" onClick={() => void save()}>
            {t("Save")}
          </button>
        </>
      }
    >
      <p>{t("Choose one. A Brave key is used first when both are set.")}</p>
      <Field label={t("Your SearXNG address")} hint={t("SearXNG is free and open source. Run it on your computer (for example with Docker) and turn on the json format in its settings.yml. Public instances usually refuse apps.")}>
        <input value={instance} onChange={(e) => setInstance(e.target.value)} placeholder="http://localhost:8080" />
      </Field>
      <Field label={s.hasKey ? t("Brave Search key (saved; paste to replace)") : t("Brave Search key")} hint={t("From brave.com/search/api: the free plan gives a monthly allowance of searches. Stored in Windows Credential Manager.")}>
        <input type="password" value={key} onChange={(e) => setKey(e.target.value)} autoComplete="off" />
      </Field>
      <button className="link small" onClick={() => void openExternal("https://docs.searxng.org/admin/installation-docker.html")}>
        {t("How to run SearXNG")}
      </button>
    </Modal>
  );
}

function Assisted({ list }: { list: Source[] }) {
  const [id, setId] = useState(list[0]?.id ?? "");
  const { data: links } = useData(() => (id ? api.sourceLinks(id) : Promise.resolve([])), [id]);
  return (
    <>
      <Alert tone="info" title={t("Why these sites are links only")}>
        {t("LinkedIn, Indeed and similar sites forbid automated collection in their terms. The app prepares searches for your roles and area; you open them in your own browser and add what you find by hand or with “Capture this page” where allowed.")}
      </Alert>
      {list.length > 1 && (
        <select value={id} onChange={(e) => setId(e.target.value)} aria-label={t("Pack")}>
          {list.map((s) => (
            <option key={s.id} value={s.id}>
              {s.name}
            </option>
          ))}
        </select>
      )}
      {!links ? (
        <Skeleton rows={4} />
      ) : (
        <ul className="link-grid">
          {links.map(([label, url]) => (
            <li key={url}>
              <button className="card card-body link-card" onClick={() => void openExternal(url)}>
                <Icon name="external" size={14} />
                <span>{label}</span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

function Discovered() {
  const { data, reload } = useData(() => api.discoveredList());
  if (!data) return <Skeleton rows={4} />;
  if (!data.length) return <EmptyState icon={<Icon name="globe" size={28} />} title={t("Nothing discovered yet")} body={t("Open data portals (data.gov.tn, data.gouv.fr) are searched for datasets about companies, jobs and tenders in your area. Finds appear here for you to review.")} />;
  return (
    <div className="table-wrap">
      <table className="table table-compact">
        <thead>
          <tr>
            <th>{t("Found")}</th>
            <th>{t("Kind")}</th>
            <th>{t("By")}</th>
            <th>{t("Status")}</th>
            <th>
              <span className="sr-only">{t("Actions")}</span>
            </th>
          </tr>
        </thead>
        <tbody>
          {data.map((x) => (
            <tr key={x.id}>
              <td>
                <button className="link" onClick={() => void openExternal(x.url)}>
                  {x.title || x.url}
                </button>
                {x.note && <div className="small muted clamp-2">{x.note}</div>}
              </td>
              <td className="small">{x.kind}</td>
              <td className="small">{x.foundBy}</td>
              <td className="small">{t(DISCOVERED_STATUS[x.status] ?? x.status)}</td>
              <td className="row-actions">
                <button className="btn btn-small" onClick={() => void api.discoveredSet(x.id, "kept").then(reload)}>
                  {t("Keep")}
                </button>
                <button className="btn btn-small btn-ghost" onClick={() => void api.discoveredSet(x.id, "ignored").then(reload)}>
                  {t("Ignore")}
                </button>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

function Runs() {
  const { data } = useData(() => api.sourceRuns(null));
  if (!data) return <Skeleton rows={6} />;
  if (!data.length) return <EmptyState title={t("No run yet")} />;
  return (
    <div className="table-wrap">
      <table className="table table-compact">
        <thead>
          <tr>
            <th>{t("Source")}</th>
            <th>{t("Started")}</th>
            <th>{t("Result")}</th>
            <th>{t("Found")}</th>
            <th>{t("New")}</th>
            <th>{t("Updated")}</th>
            <th>{t("Errors")}</th>
          </tr>
        </thead>
        <tbody>
          {data.map((r) => (
            <tr key={r.id}>
              <td className="small">{r.sourceId}</td>
              <td className="small">{fmtDate(r.started, { dateStyle: "short", timeStyle: "short" })}</td>
              <td className="small">
                <Pill tone={r.status === "ok" ? "success" : r.status === "error" ? "error" : "info"}>{t(RUN_STATUS[r.status] ?? "Running")}</Pill> {r.note}
              </td>
              <td className="num">{r.found}</td>
              <td className="num">{r.created}</td>
              <td className="num">{r.updated}</td>
              <td className="num">{r.errors}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

function AddSource({ pack, onClose, onAdded }: { pack: string; onClose(): void; onAdded(): void }) {
  const go = useStore((s) => s.go);
  const [v, setV] = useState<NewSource>({ name: "", kind: "rss", url: "", pack, config: {} });
  const save = async () => {
    try {
      const s = await api.sourceAdd(v);
      toast(tn(1, "Source added", "Sources added"), "success");
      onAdded();
      if (v.kind === "crawler") go("builder", s.id);
    } catch (e) {
      toast((e as Error).message, "error");
    }
  };
  return (
    <Modal
      title={t("Add a source")}
      onClose={onClose}
      foot={
        <>
          <button className="btn btn-ghost" onClick={onClose}>
            {t("Cancel")}
          </button>
          <button className="btn btn-primary" disabled={!v.name.trim() || !v.url.trim()} onClick={() => void save()}>
            {v.kind === "crawler" ? t("Add and set the rules") : t("Add")}
          </button>
        </>
      }
    >
      <FormGrid>
        <Field label={t("Kind")} wide>
          <div className="choice-stack" role="radiogroup">
            {(
              [
                ["rss", "News site or feed", "The feed is found by itself from the site's address."],
                ["crawler", "Website with a list (directory, job board, members…)", "You point at the items and fields in the Scraper builder."],
                ["ckan", "Open data portal (CKAN)", "Searched for datasets about companies, jobs and tenders."],
              ] as const
            ).map(([k, label, help]) => (
              <button key={k} type="button" className="choice" role="radio" aria-checked={v.kind === k} aria-pressed={v.kind === k} onClick={() => setV({ ...v, kind: k })}>
                <strong>{t(label)}</strong>
                <span className="muted small">{t(help)}</span>
              </button>
            ))}
          </div>
        </Field>
        <Field label={t("Name")}>
          <input value={v.name} onChange={(e) => setV({ ...v, name: e.target.value })} />
        </Field>
        <Field label={t("Address")}>
          <input value={v.url} onChange={(e) => setV({ ...v, url: e.target.value })} placeholder="https://…" />
        </Field>
      </FormGrid>
      <p className="caption">{t("The app reads only what the site's robots.txt allows, one page every 2 seconds at most, and identifies itself honestly.")}</p>
    </Modal>
  );
}
