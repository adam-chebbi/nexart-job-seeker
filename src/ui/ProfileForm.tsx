import type { Profile } from "../backend";
import { Field, FormGrid } from "../design/kit";
import { SECTORS, CONTRACTS_FR, CONTRACTS_TN, sectorLabel } from "../domain/sectors";
import { t } from "../i18n";
import { TagInput } from "./TagInput";

const ROLE_HINTS_FR = ["Développeur web", "Comptable", "Commercial", "Chargé de recrutement", "Ingénieur qualité", "Assistant administratif", "Technicien maintenance", "Chef de projet", "Data analyst", "Community manager"];
const ROLE_HINTS_EN = ["Web developer", "Accountant", "Sales representative", "Recruiter", "Quality engineer", "Administrative assistant", "Maintenance technician", "Project manager", "Data analyst", "Community manager"];

/** Who you are (from the CV) and what you look for. */
export function ProfileForm({ p, set, part = "all" }: { p: Profile; set(p: Profile): void; part?: "all" | "identity" | "targets" }) {
  const contracts = p.country === "TN" ? CONTRACTS_TN : CONTRACTS_FR;
  return (
    <>
      {part !== "targets" && (
        <FormGrid>
          <Field label={t("Full name")}>
            <input value={p.fullName} onChange={(e) => set({ ...p, fullName: e.target.value })} autoComplete="name" />
          </Field>
          <Field label={t("Headline")} hint={t("One line: what you do. Used in every application.")}>
            <input value={p.headline} onChange={(e) => set({ ...p, headline: e.target.value })} />
          </Field>
          <Field label={t("Email")}>
            <input type="email" value={p.email} onChange={(e) => set({ ...p, email: e.target.value })} autoComplete="email" />
          </Field>
          <Field label={t("Phone")}>
            <input value={p.phone} onChange={(e) => set({ ...p, phone: e.target.value })} autoComplete="tel" />
          </Field>
          <Field label={t("City")}>
            <input value={p.city} onChange={(e) => set({ ...p, city: e.target.value })} />
          </Field>
          <Field label={t("LinkedIn profile")}>
            <input value={p.linkedin} onChange={(e) => set({ ...p, linkedin: e.target.value })} placeholder="https://linkedin.com/in/…" />
          </Field>
          <Field label={t("Years of experience")}>
            <input type="number" min={0} max={50} step={0.5} value={p.yearsExperience} onChange={(e) => set({ ...p, yearsExperience: Number(e.target.value) })} />
          </Field>
          <Field label={t("Application language")}>
            <select value={p.language} onChange={(e) => set({ ...p, language: e.target.value as Profile["language"] })}>
              <option value="fr">Français</option>
              <option value="en">English</option>
            </select>
          </Field>
          <Field label={t("Summary")} wide>
            <textarea rows={3} value={p.summary} onChange={(e) => set({ ...p, summary: e.target.value })} />
          </Field>
          <Field label={t("Skills")} wide hint={t("Used to score companies and offers, and in your letters.")}>
            <TagInput value={p.skills} onChange={(skills) => set({ ...p, skills })} label={t("Skills")} placeholder={t("Type a skill and press Enter")} />
          </Field>
          <Field label={t("Languages")} wide>
            <TagInput value={p.languages} onChange={(languages) => set({ ...p, languages })} label={t("Languages")} placeholder={t("e.g. Français (courant)")} />
          </Field>
        </FormGrid>
      )}
      {part !== "identity" && (
        <FormGrid>
          <Field label={t("Roles you look for")} wide hint={t("Two to five job titles, in the words recruiters use.")}>
            <TagInput value={p.targetRoles} onChange={(targetRoles) => set({ ...p, targetRoles })} label={t("Roles")} placeholder={t("Type a role and press Enter")} suggestions={p.language === "en" ? ROLE_HINTS_EN : ROLE_HINTS_FR} />
          </Field>
          <Field label={t("Sectors you prefer")} wide hint={t("Leave empty to consider every sector.")}>
            <div className="chips">
              {SECTORS.map((s) => (
                <button key={s.id} type="button" className="chip" aria-pressed={p.targetSectors.includes(s.id)} onClick={() => set({ ...p, targetSectors: p.targetSectors.includes(s.id) ? p.targetSectors.filter((x) => x !== s.id) : [...p.targetSectors, s.id] })}>
                  {sectorLabel(s.id)}
                </button>
              ))}
            </div>
          </Field>
          <Field label={t("Contracts")} wide>
            <div className="chips">
              {contracts.map((c) => (
                <button key={c} type="button" className="chip" aria-pressed={p.contracts.includes(c)} onClick={() => set({ ...p, contracts: p.contracts.includes(c) ? p.contracts.filter((x) => x !== c) : [...p.contracts, c] })}>
                  {c}
                </button>
              ))}
            </div>
          </Field>
          <Field label={t("Remote work")}>
            <label className="check">
              <input type="checkbox" checked={p.remote} onChange={(e) => set({ ...p, remote: e.target.checked })} /> {t("Also consider remote jobs")}
            </label>
          </Field>
        </FormGrid>
      )}
    </>
  );
}
