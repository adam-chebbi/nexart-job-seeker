import { useEffect, useMemo, useRef, useState } from "react";
import { api, type FieldRule, type Preview, type Rules, type Source } from "../backend";
import { Alert, EmptyState, Field, FormGrid, Icon, PageHead, Pill, toast } from "../design/kit";
import { t, tn } from "../i18n";
import { useStore } from "../store";
import { useData } from "../ui/useData";

const FIELDS: Record<Rules["mapsTo"], [string, string][]> = {
  company: [["name", "Name"], ["website", "Website"], ["phone", "Phone"], ["email", "Email"], ["address", "Address"], ["city", "City"], ["activity", "Activity"], ["description", "Description"], ["linkedin", "LinkedIn page"], ["contact_name", "Contact name"], ["contact_role", "Contact role"]],
  job: [["title", "Title"], ["company", "Company"], ["location", "Place"], ["contract", "Contract"], ["url", "Link"], ["description", "Description"], ["email", "Email"]],
  tender: [["title", "Subject"], ["buyer", "Buyer"], ["reference", "Reference"], ["url", "Link"], ["category", "Category"]],
  signal: [["title", "Title"], ["url", "Link"]],
};

const EMPTY: Rules = { startUrls: [], itemSelector: "", fields: [], nextSelector: "", maxPages: 5, render: false, mapsTo: "company", kind: null };

/**
 * No-code extraction rules: open a page, click one record, click its fields.
 * The page is a safe copy (no scripts, no images) shown in a sandbox.
 */
export function BuilderScreen() {
  const { arg, go } = useStore();
  const { data: sources, reload } = useData(() => api.sourcesList());
  const crawlers = (sources ?? []).filter((s) => s.kind === "crawler");
  const [id, setId] = useState<string>(arg ?? "");
  const source = crawlers.find((s) => s.id === id);
  useEffect(() => {
    if (!id && crawlers[0]) setId(crawlers[0].id);
  }, [crawlers, id]);

  return (
    <div className="page page-wide builder">
      <PageHead
        title={t("Scraper builder")}
        lead={t("Teach the app to read a list on a website you are allowed to read: click one record, then each field. Rules are checked against robots.txt before every run.")}
        actions={
          crawlers.length > 0 && (
            <select value={id} onChange={(e) => setId(e.target.value)} aria-label={t("Website")}>
              {crawlers.map((s) => (
                <option key={s.id} value={s.id}>
                  {s.name}
                </option>
              ))}
            </select>
          )
        }
      />
      {crawlers.length === 0 ? (
        <EmptyState icon={<Icon name="builder" size={28} />} title={t("No website to set up")} body={t("Add a website with a list in the Source manager, then come back here.")} action={<button className="btn btn-primary" onClick={() => go("sources")}>{t("Open the Source manager")}</button>} />
      ) : source ? (
        <Editor key={source.id} source={source} onSaved={reload} />
      ) : null}
    </div>
  );
}

function Editor({ source, onSaved }: { source: Source; onSaved(): void }) {
  const initial = { ...EMPTY, ...(source.config as Partial<Rules>) };
  const [rules, setRules] = useState<Rules>({ ...initial, startUrls: initial.startUrls.length ? initial.startUrls : [source.url] });
  const [url, setUrl] = useState(rules.startUrls[0] ?? source.url);
  const [preview, setPreview] = useState<Preview | null>(null);
  const [busy, setBusy] = useState(false);
  const [mode, setMode] = useState<"item" | "field" | "next" | null>(null);
  const [fieldName, setFieldName] = useState(FIELDS[rules.mapsTo][0][0]);
  const frame = useRef<HTMLIFrameElement>(null);

  const load = async (r: Rules | null = rules) => {
    setBusy(true);
    try {
      setPreview(await api.scraperPreview(url, r && r.itemSelector ? r : null, rules.render));
    } catch (e) {
      toast((e as Error).message, "error");
    } finally {
      setBusy(false);
    }
  };

  // Click-to-select inside the sandboxed copy. The frame has no scripts; listeners run here.
  useEffect(() => {
    const doc = frame.current?.contentDocument;
    if (!doc || !preview?.html) return;
    const style = doc.createElement("style");
    style.textContent = `.nx-item{outline:2px solid #8fb4ff !important;outline-offset:2px} .nx-field{outline:2px dashed #ec6b2d !important} .nx-hover{outline:2px dotted #94a2b4 !important;cursor:crosshair} a{pointer-events:auto}`;
    doc.head?.appendChild(style);
    const mark = () => {
      doc.querySelectorAll(".nx-item,.nx-field").forEach((el) => el.classList.remove("nx-item", "nx-field"));
      if (!rules.itemSelector) return;
      try {
        const items = [...doc.querySelectorAll(rules.itemSelector)];
        items.forEach((el) => el.classList.add("nx-item"));
        for (const it of items.slice(0, 50)) for (const f of rules.fields) if (f.selector) it.querySelector(f.selector)?.classList.add("nx-field");
      } catch {
        /* selector being typed */
      }
    };
    mark();
    const over = (e: Event) => mode && (e.target as Element).classList?.add("nx-hover");
    const out = (e: Event) => (e.target as Element).classList?.remove("nx-hover");
    const click = (e: MouseEvent) => {
      e.preventDefault();
      e.stopPropagation();
      const el = e.target as Element;
      if (!mode) return;
      if (mode === "item") {
        const sel = repeatingSelector(el, doc);
        setRules((r) => ({ ...r, itemSelector: sel }));
        setMode("field");
      } else if (mode === "next") {
        setRules((r) => ({ ...r, nextSelector: simpleSelector(el.closest("a") ?? el) }));
        setMode(null);
      } else if (rules.itemSelector) {
        const item = el.closest(rules.itemSelector);
        if (!item) return toast(t("Click inside one of the outlined records."), "info");
        const link = el.closest("a");
        const target = link && item.contains(link) && (fieldName === "url" || fieldName === "website" || fieldName === "email" || fieldName === "phone") ? link : el;
        const rel = item === target ? "" : relativeSelector(item, target);
        const attr = target.tagName === "A" && ["url", "website", "email", "phone", "linkedin"].includes(fieldName) ? "href" : null;
        setRules((r) => ({ ...r, fields: [...r.fields.filter((f) => f.name !== fieldName), { name: fieldName, selector: rel, attr }] }));
        const names = FIELDS[rules.mapsTo].map((x) => x[0]);
        const next = names.find((n) => n !== fieldName && !rules.fields.some((f) => f.name === n));
        if (next) setFieldName(next);
      }
    };
    doc.addEventListener("mouseover", over);
    doc.addEventListener("mouseout", out);
    doc.addEventListener("click", click, true);
    return () => {
      doc.removeEventListener("mouseover", over);
      doc.removeEventListener("mouseout", out);
      doc.removeEventListener("click", click, true);
    };
  }, [preview?.html, rules, mode, fieldName]);

  // Rows refresh as rules change.
  useEffect(() => {
    if (!preview?.allowed || !rules.itemSelector || !rules.fields.length) return;
    const h = setTimeout(() => void api.scraperPreview(url, rules, rules.render).then((p) => setPreview((old) => (old ? { ...old, rows: p.rows } : p))).catch(() => {}), 600);
    return () => clearTimeout(h);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [rules.itemSelector, JSON.stringify(rules.fields), rules.mapsTo]);

  const save = async () => {
    try {
      await api.sourceUpdate(source.id, { config: { ...source.config, ...rules, startUrls: rules.startUrls.length ? rules.startUrls : [url] } });
      toast(t("Rules saved. The next run uses them."), "success");
      onSaved();
    } catch (e) {
      toast((e as Error).message, "error");
    }
  };
  const columns = useMemo(() => rules.fields.map((f) => f.name), [rules.fields]);
  const label = (n: string) => t(FIELDS[rules.mapsTo].find((x) => x[0] === n)?.[1] ?? n);

  return (
    <div className="builder-grid">
      <section className="builder-side">
        <FormGrid>
          <Field label={t("Page address")} wide>
            <form className="row-gap" onSubmit={(e) => (e.preventDefault(), void load())}>
              <input value={url} onChange={(e) => setUrl(e.target.value)} />
              <button className={`btn ${busy ? "is-loading" : ""}`} type="submit">
                {t("Load")}
              </button>
            </form>
          </Field>
          <Field label={t("Each record is a")}>
            <select value={rules.mapsTo} onChange={(e) => (setRules({ ...rules, mapsTo: e.target.value as Rules["mapsTo"], fields: [] }), setFieldName(FIELDS[e.target.value as Rules["mapsTo"]][0][0]))}>
              <option value="company">{t("Company")}</option>
              <option value="job">{t("Job offer")}</option>
              <option value="tender">{t("Tender")}</option>
            </select>
          </Field>
          <Field label={t("Page needs a browser")} hint={t("Only for pages that show nothing without JavaScript. Slower.")}>
            <label className="switch">
              <input type="checkbox" checked={rules.render} onChange={(e) => setRules({ ...rules, render: e.target.checked })} />
              <span>{rules.render ? t("Yes") : t("No")}</span>
            </label>
          </Field>
        </FormGrid>
        <ol className="steps">
          <li className={rules.itemSelector ? "done" : ""}>
            <button className={`btn btn-small ${mode === "item" ? "btn-primary" : ""}`} onClick={() => setMode(mode === "item" ? null : "item")} disabled={!preview?.allowed}>
              1. {t("Click one record")}
            </button>
            {rules.itemSelector && <code className="small">{rules.itemSelector}</code>}
          </li>
          <li className={rules.fields.length ? "done" : ""}>
            <div className="row-gap">
              <button className={`btn btn-small ${mode === "field" ? "btn-primary" : ""}`} onClick={() => setMode(mode === "field" ? null : "field")} disabled={!rules.itemSelector}>
                2. {t("Click a field:")}
              </button>
              <select value={fieldName} onChange={(e) => setFieldName(e.target.value)} aria-label={t("Field")}>
                {FIELDS[rules.mapsTo].map(([k, v]) => (
                  <option key={k} value={k}>
                    {t(v)}
                  </option>
                ))}
              </select>
            </div>
            <ul className="field-rules">
              {rules.fields.map((f) => (
                <FieldRow key={f.name} f={f} label={label(f.name)} onChange={(nf) => setRules({ ...rules, fields: rules.fields.map((x) => (x.name === f.name ? nf : x)) })} onRemove={() => setRules({ ...rules, fields: rules.fields.filter((x) => x.name !== f.name) })} />
              ))}
            </ul>
          </li>
          <li className={rules.nextSelector ? "done" : ""}>
            <button className={`btn btn-small ${mode === "next" ? "btn-primary" : ""}`} onClick={() => setMode(mode === "next" ? null : "next")} disabled={!preview?.allowed}>
              3. {t("Click the “next page” link (optional)")}
            </button>
            {rules.nextSelector && <code className="small">{rules.nextSelector}</code>}
            <label className="field">
              <span>{t("Pages at most")}</span>
              <input type="number" min={1} max={200} value={rules.maxPages} onChange={(e) => setRules({ ...rules, maxPages: Number(e.target.value) })} />
            </label>
          </li>
        </ol>
        <details>
          <summary className="small">{t("Edit the selectors by hand")}</summary>
          <Field label={t("Record selector (CSS)")}>
            <input value={rules.itemSelector} onChange={(e) => setRules({ ...rules, itemSelector: e.target.value })} />
          </Field>
          <Field label={t("Start pages, one per line")}>
            <textarea rows={3} value={rules.startUrls.join("\n")} onChange={(e) => setRules({ ...rules, startUrls: e.target.value.split("\n").map((x) => x.trim()).filter(Boolean) })} />
          </Field>
        </details>
        <button className="btn btn-primary" disabled={!rules.itemSelector || !rules.fields.length} onClick={() => void save()}>
          {t("Save the rules")}
        </button>
      </section>
      <section className="builder-main">
        {!preview ? (
          <EmptyState icon={<Icon name="globe" size={28} />} title={t("Load the page")} body={t("A safe copy is shown here: no scripts run and no images load.")} />
        ) : !preview.allowed ? (
          <Alert tone="warning" title={t("This page is closed to tools")}>
            {t("Its robots.txt asks automated tools not to read it, so the app will not. Use the site yourself, or find the same data in an open source.")}
          </Alert>
        ) : (
          <>
            <p className="small muted">
              {mode === "item" ? t("Click one record in the page (a company card, a job row…).") : mode === "field" ? t("Click the {field} inside an outlined record.", { field: label(fieldName) }) : mode === "next" ? t("Click the link to the next page.") : t("Choose a step on the left.")}
            </p>
            <iframe ref={frame} className="builder-frame" title={t("Safe copy of the page")} sandbox="allow-same-origin" srcDoc={preview.html} />
            <h3 className="section-h">
              {t("What the rules read")} <Pill>{tn(preview.rows.length, "{n} record", "{n} records")}</Pill>
            </h3>
            {preview.rows.length > 0 && (
              <div className="table-wrap">
                <table className="table table-compact">
                  <thead>
                    <tr>
                      {columns.map((c) => (
                        <th key={c}>{label(c)}</th>
                      ))}
                    </tr>
                  </thead>
                  <tbody>
                    {preview.rows.slice(0, 20).map((r, i) => (
                      <tr key={i}>
                        {columns.map((c) => (
                          <td key={c} className="small truncate">
                            {r[c] ?? ""}
                          </td>
                        ))}
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </>
        )}
      </section>
    </div>
  );
}

function FieldRow({ f, label, onChange, onRemove }: { f: FieldRule; label: string; onChange(f: FieldRule): void; onRemove(): void }) {
  return (
    <li className="field-rule">
      <strong className="small">{label}</strong>
      <input className="small" value={f.selector} onChange={(e) => onChange({ ...f, selector: e.target.value })} aria-label={t("Selector for {field}", { field: label })} placeholder={t("(the record itself)")} />
      <select className="small" value={f.attr ?? ""} onChange={(e) => onChange({ ...f, attr: e.target.value || null })} aria-label={t("Read")}>
        <option value="">{t("Text")}</option>
        <option value="href">{t("Link")}</option>
        <option value="title">title</option>
        <option value="data-email">data-email</option>
      </select>
      <button className="btn btn-ghost btn-small btn-icon" onClick={onRemove} aria-label={t("Remove")}>
        <Icon name="close" size={14} />
      </button>
    </li>
  );
}

// ---------- selector helpers ----------

const cssEscape = (s: string) => CSS.escape(s);

function classesOf(el: Element): string[] {
  return [...el.classList].filter((c) => !c.startsWith("nx-") && !/\d{3,}|^(active|selected|hover|open|odd|even|first|last)$/.test(c)).slice(0, 2);
}

export function simpleSelector(el: Element): string {
  const tag = el.tagName.toLowerCase();
  const cls = classesOf(el);
  return cls.length ? `${tag}.${cls.map(cssEscape).join(".")}` : tag;
}

/** Walk up from the click until the selector matches several siblings-like elements: that is a record. */
function repeatingSelector(el: Element, doc: Document): string {
  let cur: Element | null = el;
  let best = simpleSelector(el);
  while (cur && cur !== doc.body) {
    const sel = simpleSelector(cur);
    const parent: Element | null = cur.parentElement;
    const scoped = parent && parent !== doc.body ? `${simpleSelector(parent)} > ${sel}` : sel;
    const n = doc.querySelectorAll(scoped).length;
    if (n >= 3 && n <= 500) return scoped;
    best = scoped;
    cur = parent;
  }
  return best;
}

function relativeSelector(root: Element, el: Element): string {
  const parts: string[] = [];
  let cur: Element | null = el;
  while (cur && cur !== root) {
    parts.unshift(simpleSelector(cur));
    cur = cur.parentElement;
  }
  // Shortest suffix that still finds this element first inside the record.
  for (let i = parts.length - 1; i >= 0; i--) {
    const sel = parts.slice(i).join(" ");
    if (root.querySelector(sel) === el) return sel;
  }
  return parts.join(" > ");
}
