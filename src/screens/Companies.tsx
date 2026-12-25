import { useEffect, useMemo, useState } from "react";
import { api, type Area, type Company, type CompanyFilter } from "../backend";
import { Alert, EmptyState, Icon, PageHead, Pill, Skeleton, Tabs, toast, useContextMenu } from "../design/kit";
import { KINDS, SECTORS, SIZES, STATUSES, sectorLabel } from "../domain/sectors";
import { t, tn } from "../i18n";
import { useStore } from "../store";
import { num } from "../ui/format";
import { useData } from "../ui/useData";
import { MapView, type MapArea } from "./MapView";
import { STATUS_LABEL, KIND_LABEL, ScoreBadge } from "./labels";

type View = "list" | "map";
const PAGE = 100;

export function baseFilter(country: string): CompanyFilter {
  return { q: "", country: country || null, regions: [], delegations: [], sectors: [], sizes: [], kinds: [], statuses: [], contact: "", hiring: false, minScore: 0, bbox: null, withCoords: false, sort: "score", limit: PAGE, offset: 0 };
}

export function CompaniesScreen() {
  const { profile, openCompany, go } = useStore();
  const [view, setView] = useState<View>(() => (localStorage.getItem("nexart-js:companies-view") as View) || "list");
  const [f, setF] = useState<CompanyFilter>(() => ({ ...baseFilter(profile.country), regions: profile.regions.slice(0, 1) }));
  const [q, setQ] = useState("");
  const [selected, setSelected] = useState<Set<number>>(new Set());
  const { data: geo } = useData(() => (profile.country ? api.geoAreas(profile.country) : Promise.resolve(null)), [profile.country]);
  const [places, setPlaces] = useState<string[]>([]);
  useEffect(() => localStorage.setItem("nexart-js:companies-view", view), [view]);
  useEffect(() => {
    const id = setTimeout(() => setF((x) => ({ ...x, q, offset: 0 })), 220);
    return () => clearTimeout(id);
  }, [q]);
  useEffect(() => {
    if (f.regions.length === 1 && profile.country) api.geoPlaces(profile.country, f.regions[0]).then(setPlaces).catch(() => setPlaces([]));
    else setPlaces([]);
  }, [f.regions, profile.country]);

  const { data: page, error, loading } = useData(() => api.companiesList(f), [JSON.stringify(f)]);
  const { data: pins } = useData(() => (view === "map" ? api.companiesPins({ ...f, withCoords: true, limit: 5000, offset: 0 }) : Promise.resolve([])), [view, JSON.stringify({ ...f, offset: 0 })]);

  const areas = geo?.areas ?? [];
  const center: MapArea = useMemo(() => {
    const a = areas.find((x) => x.code === f.regions[0]);
    if (a) return { lat: a.lat, lon: a.lon, zoom: 10 };
    return profile.country === "FR" ? { lat: 46.6, lon: 2.4, zoom: 6 } : { lat: 34.8, lon: 9.6, zoom: 7 };
  }, [areas, f.regions, profile.country]);

  const set = (patch: Partial<CompanyFilter>) => {
    setF((x) => ({ ...x, ...patch, offset: 0 }));
    setSelected(new Set());
  };
  const toggleIn = (key: "sectors" | "sizes" | "kinds" | "statuses", v: string) => set({ [key]: f[key].includes(v) ? f[key].filter((x) => x !== v) : [...f[key], v] });
  const rows = page?.rows ?? [];
  const total = page?.total ?? 0;
  const ids = [...selected];

  const bulk = async (status: string) => {
    await api.companiesSetStatus(ids, status);
    toast(tn(ids.length, "{n} company updated", "{n} companies updated"), "success");
    setSelected(new Set());
    useStore.getState().bump();
  };

  return (
    <div className="page page-wide companies">
      <PageHead
        title={t("Companies")}
        lead={t("Every company found by your sources, scored against your profile. Open one to see each fact with its source.")}
        actions={<Tabs items={[{ id: "list", label: t("List") }, { id: "map", label: t("Map") }]} value={view} onChange={(v) => setView(v as View)} label={t("View")} />}
      />
      <div className="filters" role="search">
        <input type="search" className="filter-q" placeholder={t("Name, activity, city…")} value={q} onChange={(e) => setQ(e.target.value)} aria-label={t("Search companies")} />
        <AreaSelect areas={areas} regions={geo?.regions ?? []} value={f.regions[0] ?? ""} onChange={(v) => set({ regions: v ? [v] : [], delegations: [] })} country={profile.country} />
        {places.length > 0 && (
          <select value={f.delegations[0] ?? ""} onChange={(e) => set({ delegations: e.target.value ? [e.target.value] : [] })} aria-label={profile.country === "TN" ? t("Delegation") : t("Commune")}>
            <option value="">{profile.country === "TN" ? t("All delegations") : t("All communes")}</option>
            {places.map((p) => (
              <option key={p}>{p}</option>
            ))}
          </select>
        )}
        <select value={f.contact} onChange={(e) => set({ contact: e.target.value as CompanyFilter["contact"] })} aria-label={t("Contact")}>
          <option value="">{t("Any contact")}</option>
          <option value="any">{t("Has a contact")}</option>
          <option value="email">{t("Has an email")}</option>
          <option value="hr">{t("Has an HR email")}</option>
          <option value="decision">{t("Has a named decision-maker")}</option>
        </select>
        <select value={String(f.minScore)} onChange={(e) => set({ minScore: Number(e.target.value) })} aria-label={t("Minimum match")}>
          <option value="0">{t("Any match")}</option>
          <option value="40">{t("Match 40+")}</option>
          <option value="60">{t("Match 60+")}</option>
          <option value="75">{t("Match 75+")}</option>
        </select>
        <label className="check">
          <input type="checkbox" checked={f.hiring} onChange={(e) => set({ hiring: e.target.checked })} /> {t("Hiring now")}
        </label>
        <select value={f.sort} onChange={(e) => set({ sort: e.target.value })} aria-label={t("Sort")}>
          <option value="score">{t("Best match first")}</option>
          <option value="updated">{t("Recently updated")}</option>
          <option value="name">{t("Name")}</option>
        </select>
      </div>
      <details className="filters-more">
        <summary>
          <Icon name="filter" size={14} /> {t("Sector, size, type and status")}
          {f.sectors.length + f.sizes.length + f.kinds.length + f.statuses.length > 0 && <span className="badge badge-quiet">{f.sectors.length + f.sizes.length + f.kinds.length + f.statuses.length}</span>}
        </summary>
        <ChipGroup label={t("Sector")} values={SECTORS.map((s) => [s.id, sectorLabel(s.id)])} on={f.sectors} toggle={(v) => toggleIn("sectors", v)} />
        <ChipGroup label={t("Size")} values={SIZES.map((s) => [s, t("{n} employees", { n: s })])} on={f.sizes} toggle={(v) => toggleIn("sizes", v)} />
        <ChipGroup label={t("Type")} values={KINDS.map((k) => [k, t(KIND_LABEL[k])])} on={f.kinds} toggle={(v) => toggleIn("kinds", v)} />
        <ChipGroup label={t("Status")} values={STATUSES.map((s) => [s, t(STATUS_LABEL[s])])} on={f.statuses} toggle={(v) => toggleIn("statuses", v)} />
        <button className="btn btn-ghost btn-small" onClick={() => set({ ...baseFilter(profile.country), q: f.q })}>
          {t("Clear filters")}
        </button>
      </details>

      {error && <Alert tone="error">{error}</Alert>}
      <div className="row-between list-meta">
        <span className="muted" aria-live="polite">
          {loading && !page ? t("Loading…") : tn(total, "{n} company", "{n} companies")}
          {view === "map" && pins ? ` · ${tn(pins.length, "{n} on the map", "{n} on the map")}` : ""}
        </span>
        {selected.size > 0 && (
          <div className="bulk" role="toolbar" aria-label={t("Selected companies")}>
            <span>{tn(selected.size, "{n} selected", "{n} selected")}</span>
            <button className="btn btn-small btn-primary" onClick={() => go("outreach", `companies:${ids.join(",")}`)}>
              <Icon name="send" size={14} /> {t("Prepare applications")}
            </button>
            <button className="btn btn-small" onClick={() => void bulk("target")}>{t("Mark as target")}</button>
            <button className="btn btn-small btn-ghost" onClick={() => void bulk("excluded")}>{t("Exclude")}</button>
          </div>
        )}
      </div>

      {view === "map" ? (
        <MapView pins={pins ?? []} center={center} onOpen={openCompany} />
      ) : !page ? (
        <Skeleton rows={8} />
      ) : rows.length === 0 ? (
        <EmptyState
          icon={<Icon name="company" size={28} />}
          title={total === 0 && !f.q ? t("No companies yet") : t("No company matches these filters")}
          body={total === 0 && !f.q ? t("Turn on sources for your area and run them; companies appear here as they are found.") : t("Widen the area or remove a filter.")}
          action={total === 0 && !f.q ? <button className="btn btn-primary" onClick={() => go("sources")}>{t("Open the Source manager")}</button> : undefined}
        />
      ) : (
        <CompanyTable rows={rows} selected={selected} setSelected={setSelected} onOpen={openCompany} />
      )}
      {view === "list" && total > PAGE && (
        <div className="pager">
          <button className="btn btn-small" disabled={f.offset === 0} onClick={() => setF((x) => ({ ...x, offset: Math.max(0, x.offset - PAGE) }))}>
            {t("Previous")}
          </button>
          <span className="muted">{t("{a}–{b} of {n}", { a: num(f.offset + 1), b: num(Math.min(total, f.offset + PAGE)), n: num(total) })}</span>
          <button className="btn btn-small" disabled={f.offset + PAGE >= total} onClick={() => setF((x) => ({ ...x, offset: x.offset + PAGE }))}>
            {t("Next")}
          </button>
        </div>
      )}
    </div>
  );
}

function AreaSelect({ areas, regions, value, onChange, country }: { areas: Area[]; regions: Area[]; value: string; onChange(v: string): void; country: string }) {
  const label = country === "TN" ? t("Governorate") : t("Département");
  if (country === "FR" && regions.length)
    return (
      <select value={value} onChange={(e) => onChange(e.target.value)} aria-label={label}>
        <option value="">{t("All départements")}</option>
        {regions.map((r) => (
          <optgroup key={r.code} label={r.name}>
            {areas
              .filter((a) => a.parent === r.code)
              .map((a) => (
                <option key={a.code} value={a.code}>
                  {a.code} · {a.name}
                </option>
              ))}
          </optgroup>
        ))}
      </select>
    );
  return (
    <select value={value} onChange={(e) => onChange(e.target.value)} aria-label={label}>
      <option value="">{t("All governorates")}</option>
      {areas.map((a) => (
        <option key={a.code} value={a.code}>
          {a.name}
        </option>
      ))}
    </select>
  );
}

function ChipGroup({ label, values, on, toggle }: { label: string; values: [string, string][]; on: string[]; toggle(v: string): void }) {
  return (
    <fieldset className="chip-group">
      <legend className="field-label">{label}</legend>
      <div className="chips">
        {values.map(([id, text]) => (
          <button key={id} type="button" className="chip" aria-pressed={on.includes(id)} onClick={() => toggle(id)}>
            {text}
          </button>
        ))}
      </div>
    </fieldset>
  );
}

function CompanyTable({ rows, selected, setSelected, onOpen }: { rows: Company[]; selected: Set<number>; setSelected(s: Set<number>): void; onOpen(id: number): void }) {
  const [focus, setFocus] = useState(0);
  const all = rows.length > 0 && rows.every((r) => selected.has(r.id));
  const toggle = (id: number) => {
    const s = new Set(selected);
    if (s.has(id)) s.delete(id);
    else s.add(id);
    setSelected(s);
  };
  const ctx = useContextMenu(() => {
    const r = rows[focus];
    if (!r) return [];
    return [
      { label: t("Open"), run: () => onOpen(r.id) },
      { label: selected.has(r.id) ? t("Unselect") : t("Select"), run: () => toggle(r.id) },
      ...(r.website ? [{ label: t("Copy the website"), run: () => void navigator.clipboard.writeText(r.website!) }] : []),
      { label: t("Mark as target"), run: () => void api.companiesSetStatus([r.id], "target").then(() => useStore.getState().bump()), separated: true },
      { label: t("Exclude"), run: () => void api.companiesSetStatus([r.id], "excluded").then(() => useStore.getState().bump()), danger: true },
    ];
  }, t("Company actions"));
  return (
    <div className="table-wrap">
      <table className="table table-compact companies-table">
        <thead>
          <tr>
            <th className="col-check">
              <input type="checkbox" checked={all} onChange={() => setSelected(all ? new Set() : new Set(rows.map((r) => r.id)))} aria-label={t("Select all on this page")} />
            </th>
            <th>{t("Match")}</th>
            <th>{t("Company")}</th>
            <th>{t("Sector")}</th>
            <th>{t("Place")}</th>
            <th>{t("Contacts")}</th>
            <th>{t("Status")}</th>
          </tr>
        </thead>
        <tbody
          onKeyDown={(e) => {
            if (e.key === "ArrowDown") setFocus((i) => Math.min(rows.length - 1, i + 1));
            else if (e.key === "ArrowUp") setFocus((i) => Math.max(0, i - 1));
            else if (e.key === "Enter") onOpen(rows[focus].id);
            else if (e.key === " ") toggle(rows[focus].id);
            else return;
            e.preventDefault();
            (e.currentTarget.children[Math.min(rows.length - 1, Math.max(0, focus + (e.key === "ArrowDown" ? 1 : e.key === "ArrowUp" ? -1 : 0)))] as HTMLElement | undefined)?.focus();
          }}
        >
          {rows.map((r, i) => (
            <tr key={r.id} tabIndex={i === focus ? 0 : -1} aria-selected={selected.has(r.id)} onFocus={() => setFocus(i)} onDoubleClick={() => onOpen(r.id)} onContextMenu={(e) => { setFocus(i); ctx.bind.onContextMenu(e); }}>
              <td className="col-check">
                <input type="checkbox" checked={selected.has(r.id)} onChange={() => toggle(r.id)} aria-label={t("Select {name}", { name: r.name })} />
              </td>
              <td>
                <ScoreBadge score={r.score} />
              </td>
              <td>
                <button className="link row-link" onClick={() => onOpen(r.id)}>
                  {r.name}
                </button>
                <div className="muted small truncate">{r.activity ?? r.domain ?? ""}</div>
              </td>
              <td className="small">{sectorLabel(r.sector)}</td>
              <td className="small">{[r.delegation ?? r.city, r.region].filter(Boolean).join(" · ") || "—"}</td>
              <td className="small">
                {r.emails > 0 ? <Pill tone="success">{tn(r.emails, "{n} email", "{n} emails")}</Pill> : r.phone ? <Pill>{t("Phone")}</Pill> : <span className="muted">—</span>}
                {r.hiring && <Pill tone="info">{t("Hiring")}</Pill>}
              </td>
              <td className="small">{t(STATUS_LABEL[r.status] ?? r.status)}</td>
            </tr>
          ))}
        </tbody>
      </table>
      {ctx.menu}
    </div>
  );
}
