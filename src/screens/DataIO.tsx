import { useState } from "react";
import { api, saveDialog, inTauri, type ImportSpec } from "../backend";
import { Alert, Field, FormGrid, Icon, PageHead, toast } from "../design/kit";
import { t, tn } from "../i18n";
import { useStore } from "../store";
import { baseFilter } from "./Companies";

const COMPANY_FIELDS: [string, string][] = [
  ["name", "Name"], ["legalId", "Registration number"], ["area", "Governorate / département code"], ["delegation", "Delegation / commune"], ["city", "City"], ["address", "Address"], ["phone", "Phone"], ["email", "Email"],
  ["website", "Website"], ["activity", "Activity"], ["description", "Description"], ["contactName", "Contact name"], ["contactRole", "Contact role"], ["contactEmail", "Contact email"], ["lat", "Latitude"], ["lon", "Longitude"],
];
const JOB_FIELDS: [string, string][] = [["title", "Title"], ["company", "Company"], ["location", "Place"], ["contract", "Contract"], ["url", "Link"], ["email", "Email"], ["description", "Description"]];

/** Export Center and manual imports. */
export function DataScreen() {
  return (
    <div className="page">
      <PageHead title={t("Import and export")} lead={t("Take your data anywhere (Excel, CSV, JSON) and bring in lists you already have. Every imported fact is recorded with “Manual import” as its source.")} />
      <Export />
      <Import />
    </div>
  );
}

function Export() {
  const profile = useStore((s) => s.profile);
  const [kind, setKind] = useState("companies");
  const [format, setFormat] = useState("xlsx");
  const [busy, setBusy] = useState(false);
  const run = async () => {
    const date = new Date().toISOString().slice(0, 10);
    const path = await saveDialog(`nexart-${kind}-${date}.${format}`, format);
    if (!path) return;
    setBusy(true);
    try {
      const n = await api.exportData(kind, { ...baseFilter(profile.country), limit: 100000 }, format, path);
      toast(tn(n, "{n} row exported", "{n} rows exported"), "success");
    } catch (e) {
      toast((e as Error).message, "error");
    } finally {
      setBusy(false);
    }
  };
  return (
    <section className="panel" aria-labelledby="h-export">
      <h2 id="h-export" className="section-h">
        <Icon name="download" /> {t("Export")}
      </h2>
      <FormGrid>
        <Field label={t("What")}>
          <select value={kind} onChange={(e) => setKind(e.target.value)}>
            <option value="companies">{t("Companies (with sources)")}</option>
            <option value="contacts">{t("Contacts")}</option>
            <option value="jobs">{t("Job offers")}</option>
            <option value="tenders">{t("Tenders")}</option>
          </select>
        </Field>
        <Field label={t("Format")}>
          <select value={format} onChange={(e) => setFormat(e.target.value)}>
            <option value="xlsx">Excel (.xlsx)</option>
            <option value="csv">CSV</option>
            <option value="json">JSON</option>
          </select>
        </Field>
      </FormGrid>
      <p className="caption">{t("Exports contain personal data of the people listed. Keep them private and delete them when your search ends.")}</p>
      <button className={`btn btn-primary ${busy ? "is-loading" : ""}`} disabled={!inTauri || busy} onClick={() => void run()}>
        {t("Export…")}
      </button>
    </section>
  );
}

function Import() {
  const profile = useStore((s) => s.profile);
  const [spec, setSpec] = useState<ImportSpec>({ format: "csv", text: "", target: "company", country: profile.country || "TN", mapping: {}, label: "" });
  const [columns, setColumns] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const fields = spec.target === "job" ? JOB_FIELDS : COMPANY_FIELDS;

  const pick = async (file: File) => {
    if (file.size > 20 * 1024 * 1024) return toast(t("The file is larger than 20 MB."), "error");
    const text = await file.text();
    const format = file.name.toLowerCase().endsWith(".json") ? "json" : "csv";
    const cols = await api.importColumns(format, text);
    // Guess the mapping from column names.
    const mapping: Record<string, string> = {};
    for (const [k, label] of fields) {
      const hit = cols.find((c) => [k, label, t(label)].some((x) => c.toLowerCase().replace(/[^a-z]/g, "") === x.toLowerCase().replace(/[^a-z]/g, "")));
      if (hit) mapping[k] = hit;
    }
    setColumns(cols);
    setSpec({ ...spec, format, text, mapping, label: file.name });
  };

  const run = async () => {
    setBusy(true);
    try {
      const r = await api.importData(spec);
      toast(t("Imported: {found} read, {created} new, {updated} updated.", { found: r.found, created: r.created, updated: r.updated }), "success");
      useStore.getState().bump();
      setColumns([]);
      setSpec({ ...spec, text: "", mapping: {}, label: "" });
    } catch (e) {
      toast((e as Error).message, "error");
    } finally {
      setBusy(false);
    }
  };

  return (
    <section className="panel" aria-labelledby="h-import">
      <h2 id="h-import" className="section-h">
        <Icon name="upload" /> {t("Import")}
      </h2>
      <FormGrid>
        <Field label={t("Records are")}>
          <select value={spec.target} onChange={(e) => setSpec({ ...spec, target: e.target.value as ImportSpec["target"], mapping: {} })}>
            <option value="company">{t("Companies")}</option>
            <option value="job">{t("Job offers")}</option>
          </select>
        </Field>
        <Field label={t("Country")}>
          <select value={spec.country} onChange={(e) => setSpec({ ...spec, country: e.target.value })}>
            <option value="TN">{t("Tunisia")}</option>
            <option value="FR">{t("France")}</option>
          </select>
        </Field>
        <Field label={t("File (CSV or JSON)")} wide>
          <input type="file" accept=".csv,.json,.txt" onChange={(e) => e.target.files?.[0] && void pick(e.target.files[0])} />
        </Field>
      </FormGrid>
      {columns.length > 0 && (
        <>
          <h3 className="section-h">{t("Match the columns")}</h3>
          <div className="mapping">
            {fields.map(([k, label]) => (
              <label key={k} className="field">
                <span>{t(label)}</span>
                <select value={spec.mapping[k] ?? ""} onChange={(e) => setSpec({ ...spec, mapping: { ...spec.mapping, [k]: e.target.value } })}>
                  <option value="">—</option>
                  {columns.map((c) => (
                    <option key={c}>{c}</option>
                  ))}
                </select>
              </label>
            ))}
          </div>
          {!spec.mapping[spec.target === "job" ? "title" : "name"] && <Alert tone="warning">{spec.target === "job" ? t("Choose the column with the title.") : t("Choose the column with the company name.")}</Alert>}
          <p className="caption">{t("Import only lists you have the right to use. Duplicates are merged with companies already known.")}</p>
          <button className={`btn btn-primary ${busy ? "is-loading" : ""}`} disabled={busy || !spec.mapping[spec.target === "job" ? "title" : "name"]} onClick={() => void run()}>
            {t("Import {name}", { name: spec.label })}
          </button>
        </>
      )}
    </section>
  );
}
