// Sector ids are shared with src-tauri/src/classify.rs (SECTORS).
import { getLang } from "../i18n";

export const SECTORS: { id: string; fr: string; en: string }[] = [
  { id: "it_software", fr: "Informatique et logiciel", en: "Software and IT" },
  { id: "telecom", fr: "Télécommunications", en: "Telecommunications" },
  { id: "engineering", fr: "Ingénierie", en: "Engineering" },
  { id: "industry", fr: "Industrie", en: "Manufacturing" },
  { id: "energy", fr: "Énergie et environnement", en: "Energy and environment" },
  { id: "construction", fr: "Construction", en: "Construction" },
  { id: "transport_logistics", fr: "Transport et logistique", en: "Transport and logistics" },
  { id: "retail", fr: "Commerce et distribution", en: "Retail and distribution" },
  { id: "hospitality_tourism", fr: "Tourisme et hôtellerie", en: "Tourism and hospitality" },
  { id: "health", fr: "Santé", en: "Healthcare" },
  { id: "finance", fr: "Banque et assurance", en: "Banking and insurance" },
  { id: "consulting", fr: "Conseil", en: "Consulting" },
  { id: "legal_accounting", fr: "Droit et comptabilité", en: "Legal and accounting" },
  { id: "education", fr: "Éducation et formation", en: "Education and training" },
  { id: "media_marketing", fr: "Communication et marketing", en: "Marketing and media" },
  { id: "agri_food", fr: "Agroalimentaire", en: "Food and agriculture" },
  { id: "textile", fr: "Textile", en: "Textiles" },
  { id: "automotive", fr: "Automobile et aéronautique", en: "Automotive and aerospace" },
  { id: "public", fr: "Service public", en: "Public service" },
  { id: "ngo", fr: "Associatif", en: "Non-profit" },
  { id: "real_estate", fr: "Immobilier", en: "Real estate" },
];

const BY_ID = new Map(SECTORS.map((s) => [s.id, s]));

export function sectorLabel(id: string | null | undefined): string {
  if (!id) return "—";
  const s = BY_ID.get(id);
  return s ? (getLang() === "fr" ? s.fr : s.en) : id;
}

export const SIZES = ["1-9", "10-49", "50-249", "250+"] as const;

export const KINDS = ["company", "public_body", "startup", "investor", "recruiter"] as const;

/** Pipeline statuses, shared with search.rs STATUSES. */
export const STATUSES = ["new", "target", "applied", "replied", "interview", "offer", "rejected", "excluded"] as const;
export type CompanyStatus = (typeof STATUSES)[number];

export const CONTRACTS_FR = ["CDI", "CDD", "Stage", "Alternance", "Freelance", "Intérim"];
export const CONTRACTS_TN = ["CDI", "CDD", "SIVP", "Stage", "Freelance", "Karama"];
