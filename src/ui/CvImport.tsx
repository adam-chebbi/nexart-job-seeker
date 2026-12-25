import { useState } from "react";
import { api, type Profile } from "../backend";
import { Alert, Icon, Pill, toast } from "../design/kit";
import { parseCv, type CvFields, type CvParse } from "../domain/cv/parse";
import { fileToBase64, fileToText } from "../domain/cv/text";
import { t } from "../i18n";
import { useStore } from "../store";

const LABEL: Record<keyof CvFields, string> = {
  fullName: "Full name", email: "Email", phone: "Phone", city: "City", linkedin: "LinkedIn", headline: "Headline", summary: "Summary", skills: "Skills", languages: "Languages",
  yearsExperience: "Years of experience", experiences: "Experience", education: "Education",
};
const CONF_TONE = { high: "success", medium: "info", low: "warning" } as const;
const CONF_LABEL = { high: "Sure", medium: "Likely", low: "Check" } as const;

/**
 * Upload a CV: it is read on this computer (no AI), each field is shown with
 * the line it came from, and the person accepts what is right.
 */
export function CvImport({ profile, onApply }: { profile: Profile; onApply(p: Profile): void }) {
  const ai = useStore((s) => s.ai);
  const [busy, setBusy] = useState(false);
  const [refining, setRefining] = useState(false);
  const [parsed, setParsed] = useState<CvParse | null>(null);
  const [text, setText] = useState("");
  const [take, setTake] = useState<Set<keyof CvFields>>(new Set());
  const [fileName, setFileName] = useState("");
  const hasAi = !!ai && (ai.chain.length > 0 || Object.values(ai.keys).some(Boolean));

  const pick = async (file: File) => {
    setBusy(true);
    try {
      const [raw, b64] = await Promise.all([fileToText(file), fileToBase64(file)]);
      const cvFile = await api.cvStore(file.name, b64);
      const r = parseCv(raw);
      setText(raw);
      setParsed(r);
      setFileName(file.name);
      // Pre-tick what was found and is not already filled differently.
      const found = (Object.keys(r.fields) as (keyof CvFields)[]).filter((k) => {
        const v = r.fields[k];
        return Array.isArray(v) ? v.length > 0 : !!v;
      });
      setTake(new Set(found));
      onApply({ ...profile, cvFile, language: profile.language || r.lang });
    } catch (e) {
      toast((e as Error).message, "error");
    } finally {
      setBusy(false);
    }
  };

  const refine = async () => {
    if (!parsed) return;
    setRefining(true);
    try {
      const r = await api.cvRefine(text);
      const merged = { ...parsed.fields } as CvFields;
      const conf = { ...parsed.confidence };
      for (const k of Object.keys(LABEL) as (keyof CvFields)[]) {
        const v = (r as Record<string, unknown>)[k];
        const empty = Array.isArray(merged[k]) ? (merged[k] as unknown[]).length === 0 : !merged[k];
        if (v != null && v !== "" && (!Array.isArray(v) || v.length) && (empty || conf[k] === "low")) {
          (merged as unknown as Record<string, unknown>)[k] = v;
          conf[k] = "medium";
        }
      }
      setParsed({ ...parsed, fields: merged, confidence: conf, evidence: { ...parsed.evidence } });
      setTake(new Set(Object.keys(LABEL).filter((k) => {
        const v = merged[k as keyof CvFields];
        return Array.isArray(v) ? v.length > 0 : !!v;
      }) as (keyof CvFields)[]));
      toast(t("AI pass done. Fields it filled are marked “Likely”."), "success");
    } catch (e) {
      toast((e as Error).message, "error");
    } finally {
      setRefining(false);
    }
  };

  const apply = () => {
    if (!parsed) return;
    const next = { ...profile } as Profile & Record<string, unknown>;
    for (const k of take) (next as Record<string, unknown>)[k] = parsed.fields[k];
    onApply(next);
    toast(t("Fields copied to your profile. Review them below."), "success");
    setParsed(null);
  };

  return (
    <div className="cv-import">
      <label className={`dropzone ${busy ? "is-loading" : ""}`}>
        <input type="file" accept=".pdf,.docx,.txt" onChange={(e) => e.target.files?.[0] && void pick(e.target.files[0])} />
        <Icon name="upload" size={20} />
        <span>
          <strong>{profile.cvFile ? t("Replace my CV") : t("Choose my CV")}</strong> <span className="muted">{t("PDF, Word (.docx) or text · French or English")}</span>
        </span>
        {fileName && <span className="muted small">{fileName}</span>}
      </label>
      {parsed?.empty && <Alert tone="warning" title={t("No text found in this file")}>{t("It is probably a scanned image. Export your CV as a text PDF, or fill the fields by hand below.")}</Alert>}
      {parsed && !parsed.empty && (
        <section className="panel cv-review" aria-label={t("What was read from your CV")}>
          <div className="row-between">
            <h3 className="section-h">
              {t("Read from your CV")} <Pill>{parsed.lang === "fr" ? "FR" : "EN"}</Pill>
            </h3>
            {hasAi && (
              <button className={`btn btn-small ${refining ? "is-loading" : ""}`} onClick={() => void refine()} disabled={refining}>
                <Icon name="ai" size={14} /> {t("Improve with AI")}
              </button>
            )}
          </div>
          <p className="caption">{t("Tick what is right. Each value shows the line it came from.")}</p>
          <ul className="cv-fields">
            {(Object.keys(LABEL) as (keyof CvFields)[]).map((k) => {
              const v = parsed.fields[k];
              const shown = fmt(v);
              if (!shown) return null;
              const conf = parsed.confidence[k] ?? "low";
              return (
                <li key={k}>
                  <label className="check">
                    <input
                      type="checkbox"
                      checked={take.has(k)}
                      onChange={() => {
                        const s = new Set(take);
                        if (s.has(k)) s.delete(k);
                        else s.add(k);
                        setTake(s);
                      }}
                    />
                    <span className="cv-field-label">{t(LABEL[k])}</span>
                  </label>
                  <div className="min0">
                    <div className="cv-value">{shown}</div>
                    {parsed.evidence[k] && <div className="caption truncate">“{parsed.evidence[k]}”</div>}
                  </div>
                  <Pill tone={CONF_TONE[conf]}>{t(CONF_LABEL[conf])}</Pill>
                </li>
              );
            })}
          </ul>
          <button className="btn btn-primary" onClick={apply} disabled={!take.size}>
            {t("Use the ticked fields")}
          </button>
        </section>
      )}
    </div>
  );
}

function fmt(v: unknown): string {
  if (Array.isArray(v)) {
    if (!v.length) return "";
    return v.map((x) => (typeof x === "string" ? x : [x.title ?? x.degree, x.company ?? x.school, [x.start, x.end].filter(Boolean).join("–") || x.year].filter(Boolean).join(" · "))).join(typeof v[0] === "string" ? ", " : " | ");
  }
  if (typeof v === "number") return v ? String(v) : "";
  return (v as string) ?? "";
}
