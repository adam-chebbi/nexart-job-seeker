// Reads a CV's text into profile fields, in French or English, with no AI.
// Every field carries the line it came from and a confidence, so the review
// screen can show "why" and the person confirms or corrects each value.

import type { Education, Experience } from "../../backend";

export type Confidence = "high" | "medium" | "low";

export interface CvFields {
  fullName: string;
  email: string;
  phone: string;
  city: string;
  linkedin: string;
  headline: string;
  summary: string;
  skills: string[];
  languages: string[];
  yearsExperience: number;
  experiences: Experience[];
  education: Education[];
}

export interface CvParse {
  lang: "fr" | "en";
  fields: CvFields;
  confidence: Partial<Record<keyof CvFields, Confidence>>;
  evidence: Partial<Record<keyof CvFields, string>>;
  /** True when almost no text was found (scanned PDF). */
  empty: boolean;
}

export const fold = (s: string) =>
  s
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase();

// ---------- language ----------

const FR_WORDS = ["et", "de", "des", "le", "la", "les", "en", "du", "pour", "avec", "experience", "competences", "formation", "langues", "chez", "depuis", "annee", "ans", "gestion", "projet"];
const EN_WORDS = ["and", "the", "of", "to", "in", "for", "with", "experience", "skills", "education", "languages", "at", "since", "years", "management", "project", "responsible"];

export function detectLang(text: string): "fr" | "en" {
  const words = fold(text).split(/[^a-z]+/);
  let fr = 0;
  let en = 0;
  for (const w of words) {
    if (FR_WORDS.includes(w)) fr++;
    if (EN_WORDS.includes(w)) en++;
  }
  return fr >= en ? "fr" : "en";
}

// ---------- sections ----------

type Section = "summary" | "experience" | "education" | "skills" | "languages" | "certifications" | "projects" | "interests" | "references" | "contact";

const HEADERS: [Section, string[]][] = [
  ["summary", ["profil", "profil professionnel", "resume", "a propos", "a propos de moi", "objectif", "objectif professionnel", "presentation", "profile", "summary", "professional summary", "about", "about me", "objective", "career objective"]],
  ["experience", ["experience", "experiences", "experience professionnelle", "experiences professionnelles", "parcours professionnel", "parcours", "emplois", "historique professionnel", "work experience", "professional experience", "employment", "employment history", "work history", "career"]],
  ["education", ["formation", "formations", "education", "etudes", "diplomes", "diplomes et formations", "cursus", "parcours academique", "formation academique", "academic background", "qualifications", "academic"]],
  ["skills", ["competences", "competences techniques", "competences cles", "savoir faire", "outils", "outils et technologies", "technologies", "informatique", "skills", "technical skills", "key skills", "core skills", "tools", "expertise", "hard skills", "soft skills", "savoir etre"]],
  ["languages", ["langues", "langue", "competences linguistiques", "languages", "language skills"]],
  ["certifications", ["certifications", "certificats", "certification", "certificates", "licences et certifications"]],
  ["projects", ["projets", "projets academiques", "projets personnels", "realisations", "projects", "personal projects", "achievements"]],
  ["interests", ["centres d interet", "loisirs", "activites", "vie associative", "interets", "hobbies", "interests", "activities", "volunteering", "benevolat"]],
  ["references", ["references", "referees"]],
  ["contact", ["contact", "coordonnees", "informations personnelles", "personal information", "details", "personal details"]],
];

export function headerOf(line: string): Section | null {
  const l = fold(line).replace(/[^a-z ]+/g, " ").replace(/\s+/g, " ").trim();
  if (!l || l.length > 42 || l.split(" ").length > 5) return null;
  for (const [s, words] of HEADERS) if (words.includes(l)) return s;
  return null;
}

function sections(lines: string[]): { head: string[]; parts: Map<Section, string[]> } {
  const parts = new Map<Section, string[]>();
  const head: string[] = [];
  let cur: Section | null = null;
  for (const line of lines) {
    const h = headerOf(line);
    if (h) {
      cur = h;
      if (!parts.has(h)) parts.set(h, []);
      continue;
    }
    if (cur) parts.get(cur)!.push(line);
    else head.push(line);
  }
  return { head, parts };
}

// ---------- contact details ----------

const EMAIL = /[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}/;
const LINKEDIN = /(?:https?:\/\/)?(?:[a-z]{2,3}\.)?linkedin\.com\/in\/[A-Za-z0-9_\-%]+\/?/i;
const PHONE = /(?:\+|00)(?:216|33)[\s.-]?(?:\(0\)[\s.-]?)?\d(?:[\s.-]?\d){7,8}|\b0[1-9](?:[\s.-]?\d{2}){4}\b|\b[2-9]\d(?:[\s.-]?\d{3}){2}\b|\b[2-9]\d[\s.-]?\d{2}[\s.-]?\d{2}[\s.-]?\d{2}\b/;

export function normPhone(raw: string): string {
  let d = raw.replace(/[^\d+]/g, "").replace(/^00/, "+").replace("(0)", "");
  if (d.startsWith("+33") && d[3] === "0") d = "+33" + d.slice(4);
  if (/^0[1-9]\d{8}$/.test(d)) d = "+33" + d.slice(1);
  if (/^[2-9]\d{7}$/.test(d)) d = "+216" + d;
  return d;
}

// Places shown in the profile city field. Not exhaustive: unknown places stay empty for the person to type.
const CITIES = [
  "Tunis", "Ariana", "Ben Arous", "Manouba", "La Marsa", "Carthage", "Le Bardo", "Nabeul", "Hammamet", "Zaghouan", "Bizerte", "Béja", "Jendouba", "Le Kef", "Siliana", "Sousse", "Monastir", "Mahdia", "Sfax", "Kairouan", "Kasserine", "Sidi Bouzid", "Gabès", "Médenine", "Djerba", "Tataouine", "Gafsa", "Tozeur", "Kébili",
  "Paris", "Marseille", "Lyon", "Toulouse", "Nice", "Nantes", "Montpellier", "Strasbourg", "Bordeaux", "Lille", "Rennes", "Reims", "Toulon", "Grenoble", "Dijon", "Angers", "Nîmes", "Clermont-Ferrand", "Le Havre", "Saint-Étienne", "Brest", "Tours", "Limoges", "Amiens", "Metz", "Besançon", "Perpignan", "Orléans", "Rouen", "Caen", "Nancy", "Mulhouse", "Argenteuil", "Boulogne-Billancourt", "Créteil", "Versailles", "Nanterre", "Saint-Denis", "Montreuil",
];

function findCity(lines: string[]): { city: string; line: string } | null {
  for (const line of lines) {
    const f = fold(line);
    for (const c of CITIES) {
      const fc = fold(c);
      if (new RegExp(`(^|[^a-z])${fc.replace(/[-]/g, "[- ]")}([^a-z]|$)`).test(f)) return { city: c, line };
    }
  }
  return null;
}

// ---------- name and headline ----------

const NOT_NAME = /curriculum|vitae|\bcv\b|resume|page|adresse|address|tel|phone|email|mail|ne le|nee le|born|permis|nationalit|age\b|ans\b/;

function looksLikeName(line: string): boolean {
  const t = line.trim();
  if (t.length < 4 || t.length > 48 || /\d|@|https?:|\.com|\|/.test(t)) return false;
  const words = t.split(/\s+/);
  if (words.length < 2 || words.length > 4) return false;
  if (NOT_NAME.test(fold(t)) || headerOf(t)) return false;
  return words.every((w) => /^[\p{Lu}][\p{L}'’-]*$/u.test(w) || /^[\p{Lu}'’-]{2,}$/u.test(w));
}

const titleCase = (s: string) =>
  s
    .toLowerCase()
    .split(/(\s+|-)/)
    .map((w) => (w.trim() && w !== "-" ? w[0].toUpperCase() + w.slice(1) : w))
    .join("");

// ---------- dates ----------

const MONTHS: Record<string, number> = {
  jan: 1, janv: 1, janvier: 1, january: 1, fev: 2, fevr: 2, fevrier: 2, feb: 2, february: 2, mar: 3, mars: 3, march: 3, avr: 4, avril: 4, apr: 4, april: 4, mai: 5, may: 5, juin: 6, jun: 6, june: 6, juil: 7, juillet: 7, jul: 7, july: 7, aou: 8, aout: 8, aug: 8, august: 8, sep: 9, sept: 9, septembre: 9, september: 9, oct: 10, octobre: 10, october: 10, nov: 11, novembre: 11, november: 11, dec: 12, decembre: 12, december: 12,
};
const NOW_WORDS = "aujourd hui|aujourdhui|present|actuel|actuellement|en cours|ce jour|now|current|currently|today";
const POINT = `(?:(?:\\d{1,2}[/.-])?(?:${Object.keys(MONTHS).join("|")})?\\.?\\s*(?:19|20)\\d{2}|(?:0?[1-9]|1[0-2])[/.-](?:19|20)\\d{2})`;
const RANGE = new RegExp(`(${POINT})\\s*(?:-|–|—|a|au|to|until|jusqu a)\\s*(${POINT}|${NOW_WORDS})`, "i");
const SINCE = new RegExp(`(?:depuis|since)\\s+(${POINT})`, "i");

function toMonth(p: string, nowMonth: number): number | null {
  const f = fold(p).trim();
  if (new RegExp(`^(${NOW_WORDS})$`).test(f)) return nowMonth;
  const y = f.match(/(19|20)\d{2}/);
  if (!y) return null;
  let m = 1;
  const num = f.match(/^(?:\d{1,2}[/.-])?(0?[1-9]|1[0-2])[/.-](?:19|20)\d{2}/);
  if (num) m = Number(num[1]);
  else {
    const name = f.match(/[a-z]+/);
    if (name && MONTHS[name[0]]) m = MONTHS[name[0]];
  }
  return Number(y[0]) * 12 + (m - 1);
}

export function findRange(line: string, now = new Date()): { start: string; end: string; from: number; to: number; text: string } | null {
  const nowMonth = now.getFullYear() * 12 + now.getMonth();
  const f = fold(line).replace(/'/g, " ");
  const r = f.match(RANGE);
  if (r) {
    const from = toMonth(r[1], nowMonth);
    const to = toMonth(r[2], nowMonth);
    if (from != null && to != null && to >= from) return { start: r[1].trim(), end: r[2].trim(), from, to, text: r[0] };
  }
  const s = f.match(SINCE);
  if (s) {
    const from = toMonth(s[1], nowMonth);
    if (from != null) return { start: s[1].trim(), end: "present", from, to: nowMonth, text: s[0] };
  }
  return null;
}

/** Total months covered by the ranges, overlaps counted once. */
export function monthsCovered(ranges: { from: number; to: number }[]): number {
  const sorted = [...ranges].sort((a, b) => a.from - b.from);
  let total = 0;
  let cur: { from: number; to: number } | null = null;
  for (const r of sorted) {
    if (!cur || r.from > cur.to + 1) {
      if (cur) total += cur.to - cur.from + 1;
      cur = { ...r };
    } else cur.to = Math.max(cur.to, r.to);
  }
  if (cur) total += cur.to - cur.from + 1;
  return total;
}

// ---------- lists ----------

const LANGS: [string, string[]][] = [
  ["Arabe|Arabic", ["arabe", "arabic"]],
  ["Français|French", ["francais", "french"]],
  ["Anglais|English", ["anglais", "english"]],
  ["Allemand|German", ["allemand", "german"]],
  ["Espagnol|Spanish", ["espagnol", "spanish"]],
  ["Italien|Italian", ["italien", "italian"]],
  ["Turc|Turkish", ["turc", "turkish"]],
  ["Chinois|Chinese", ["chinois", "chinese", "mandarin"]],
  ["Russe|Russian", ["russe", "russian"]],
  ["Portugais|Portuguese", ["portugais", "portuguese"]],
];
const LEVELS = ["langue maternelle", "maternelle", "native", "bilingue", "bilingual", "courant", "fluent", "professionnel", "professional", "intermediaire", "intermediate", "notions", "basic", "debutant", "beginner", "c2", "c1", "b2", "b1", "a2", "a1", "toeic", "toefl", "ielts", "delf", "dalf"];

function findLanguages(text: string, lang: "fr" | "en"): string[] {
  const out: string[] = [];
  for (const line of text.split("\n")) {
    const f = fold(line);
    // Languages in the order they appear on the line.
    const found = LANGS.map(([label, words]) => ({ label, at: Math.min(...words.map((w) => f.search(new RegExp(`\\b${w}\\b`))).filter((i) => i >= 0)) }))
      .filter((x) => Number.isFinite(x.at))
      .sort((a, b) => a.at - b.at);
    for (const { label, at } of found) {
      const name = label.split("|")[lang === "fr" ? 0 : 1];
      if (out.some((o) => o.startsWith(name))) continue;
      // The level is looked for right after the language name, before the next language.
      const nextAt = found.find((x) => x.at > at)?.at ?? at + 40;
      const after = f.slice(at, Math.min(nextAt, at + 40));
      const level = LEVELS.find((l) => after.includes(l));
      out.push(level ? `${name} (${level.toUpperCase().length <= 3 ? level.toUpperCase() : level})` : name);
    }
  }
  return out;
}

function splitList(lines: string[]): string[] {
  const out: string[] = [];
  for (const raw of lines) {
    // "Langages : Python, SQL" keeps only what follows the label.
    const line = raw.includes(":") && raw.indexOf(":") < 30 ? raw.slice(raw.indexOf(":") + 1) : raw;
    for (const piece of line.split(/[,;•·|▪●◦►✓\t]|\s{3,}|\s[-–]\s|\s\/\s/)) {
      const s = piece.replace(/^[\s\-–*o]+/, "").replace(/[.\s]+$/, "").trim();
      if (s.length >= 2 && s.length <= 40 && s.split(" ").length <= 5 && !out.some((o) => fold(o) === fold(s))) out.push(s);
    }
  }
  return out.slice(0, 40);
}

const DEGREE = /\b(licence|master|mastere|ingenieur|ingenierie|cycle d ingenieur|bac|baccalaureat|bts|dut|but|doctorat|phd|bachelor|mba|diplome|diploma|degree|msc|bsc|cap|bep|deug|dea|dess|technicien superieur|certificat)\b/;

function parseEducation(lines: string[]): Education[] {
  const out: Education[] = [];
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i].trim();
    const f = fold(line).replace(/'/g, " ");
    if (!DEGREE.test(f)) continue;
    const year = (line.match(/(?:19|20)\d{2}(?!.*(?:19|20)\d{2})/) ?? [""])[0];
    const cleaned = line.replace(RANGE, "").replace(/(?:19|20)\d{2}/g, "").replace(/^[\s\-–•|,:]+|[\s\-–•|,:]+$/g, "");
    const [degree, ...rest] = cleaned.split(/\s[-–|]\s|,\s| chez | at | à | at the /);
    let school = rest.join(", ").trim();
    if (!school && lines[i + 1] && !DEGREE.test(fold(lines[i + 1])) && lines[i + 1].length < 90) school = lines[i + 1].replace(/(?:19|20)\d{2}.*$/, "").trim();
    const y = year || (lines[i + 1]?.match(/(?:19|20)\d{2}/) ?? [""])[0];
    out.push({ degree: degree.trim(), school, year: y });
    if (out.length >= 6) break;
  }
  return out;
}

function splitTitleCompany(s: string): { title: string; company: string } {
  const cleaned = s.replace(/^[\s\-–•|,:]+|[\s\-–•|,:()]+$/g, "").trim();
  const m = cleaned.match(/^(.*?)\s+(?:chez|at|@|auprès de)\s+(.*)$/i);
  if (m) return { title: m[1].trim(), company: m[2].trim() };
  const parts = cleaned.split(/\s[-–|]\s|,\s/);
  return parts.length >= 2 ? { title: parts[0].trim(), company: parts.slice(1).join(", ").trim() } : { title: cleaned, company: "" };
}

function parseExperience(lines: string[], now: Date): { list: Experience[]; months: number } {
  const list: Experience[] = [];
  const ranges: { from: number; to: number }[] = [];
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    const r = findRange(line, now);
    if (!r) continue;
    ranges.push(r);
    // The rest of the date line, or the line above / below, names the job.
    // fold() keeps the length of NFC text, so the match position maps back to the original line.
    const at = fold(line).replace(/'/g, " ").indexOf(r.text);
    const rest = at >= 0 ? `${line.slice(0, at)} ${line.slice(at + r.text.length)}` : line;
    const sameLine = rest.replace(/\s+/g, " ").replace(/[\s\-–|:,()]+$/g, "").replace(/^[\s\-–|:,()]+/, "").trim();
    let label = sameLine.length >= 3 ? sameLine : "";
    if (!label) {
      const prev = lines[i - 1]?.trim() ?? "";
      const next = lines[i + 1]?.trim() ?? "";
      label = prev && !findRange(prev, now) && prev.length < 100 ? prev : next.length < 100 ? next : "";
      if (label === prev && next && next.length < 80 && !findRange(next, now) && !/^[-•*]/.test(next) && !label.match(/\s[-–|]\s|chez|at /i)) label = `${prev} - ${next}`;
    }
    const { title, company } = splitTitleCompany(label);
    list.push({ title, company, start: r.start, end: r.end });
    if (list.length >= 10) break;
  }
  return { list, months: monthsCovered(ranges) };
}

// ---------- main ----------

export function parseCv(text: string, now = new Date()): CvParse {
  const lines = text
    .normalize("NFC")
    .replace(/\r/g, "")
    .replace(/[\u00a0\u2007\u202f]/g, " ")
    .split("\n")
    .map((l) => l.replace(/[ \t]+$/g, "").replace(/^\s+/, ""))
    .filter((l) => l.trim().length > 0);
  const all = lines.join("\n");
  const lang = detectLang(all);
  const fields: CvFields = { fullName: "", email: "", phone: "", city: "", linkedin: "", headline: "", summary: "", skills: [], languages: [], yearsExperience: 0, experiences: [], education: [] };
  const confidence: CvParse["confidence"] = {};
  const evidence: CvParse["evidence"] = {};
  const set = <K extends keyof CvFields>(k: K, v: CvFields[K], c: Confidence, line: string) => {
    fields[k] = v;
    confidence[k] = c;
    evidence[k] = line.trim().slice(0, 160);
  };

  if (all.replace(/\s/g, "").length < 80) return { lang, fields, confidence, evidence, empty: true };

  const { head, parts } = sections(lines);

  const emailLine = lines.find((l) => EMAIL.test(l));
  if (emailLine) set("email", emailLine.match(EMAIL)![0].toLowerCase(), "high", emailLine);
  const liLine = lines.find((l) => LINKEDIN.test(l));
  if (liLine) {
    const u = liLine.match(LINKEDIN)![0];
    set("linkedin", u.startsWith("http") ? u : `https://${u}`, "high", liLine);
  }
  const phoneLine = lines.find((l) => PHONE.test(l.replace(EMAIL, "")) && !findRange(l, now));
  if (phoneLine) set("phone", normPhone(phoneLine.replace(EMAIL, "").match(PHONE)![0]), "high", phoneLine);

  // Name: an early line that looks like "First LAST".
  const top = lines.slice(0, 10);
  const nameIdx = top.findIndex(looksLikeName);
  if (nameIdx >= 0) {
    const raw = top[nameIdx].trim();
    const local = fold(fields.email.split("@")[0] ?? "");
    const matchesEmail = raw.split(/\s+/).some((w) => w.length > 2 && local.includes(fold(w)));
    set("fullName", raw === raw.toUpperCase() ? titleCase(raw) : raw.replace(/\b([\p{Lu}]{2,})\b/gu, (w) => titleCase(w)), matchesEmail ? "high" : "medium", raw);
    // Headline: the next short line that is not contact info nor a header.
    const next = lines.slice(nameIdx + 1, nameIdx + 4).find((l) => l.length >= 4 && l.length <= 90 && !EMAIL.test(l) && !PHONE.test(l) && !LINKEDIN.test(l) && !headerOf(l) && !findRange(l, now) && !findCity([l]));
    if (next) set("headline", next.replace(/^[\s\-–|]+|[\s\-–|]+$/g, ""), "medium", next);
  }

  const city = findCity([...head, ...(parts.get("contact") ?? []), ...lines.slice(0, 14)]);
  if (city) set("city", city.city, "medium", city.line);

  const summary = parts.get("summary");
  if (summary?.length) {
    const para = summary.slice(0, 6).join(" ").replace(/\s+/g, " ").trim();
    set("summary", para.slice(0, 600), "medium", summary[0]);
  }

  const skills = parts.get("skills");
  if (skills?.length) {
    const list = splitList(skills.slice(0, 25));
    if (list.length) set("skills", list, "medium", skills.slice(0, 2).join(" · "));
  }

  const langText = (parts.get("languages") ?? []).join("\n") || all;
  const languages = findLanguages(langText, lang);
  if (languages.length) set("languages", languages, parts.has("languages") ? "high" : "low", (parts.get("languages") ?? [languages.join(", ")])[0]);

  const exp = parseExperience(parts.get("experience") ?? [], now);
  if (exp.list.length) set("experiences", exp.list, "medium", (parts.get("experience") ?? [""])[0]);
  const stated = all.match(/(\d{1,2})\+?\s*(?:ans|annees|années|years?)\s*(?:d['’]\s*)?(?:experience|expérience|of experience)/i);
  if (stated) set("yearsExperience", Number(stated[1]), "high", stated[0]);
  else if (exp.months > 0) set("yearsExperience", Math.round((exp.months / 12) * 2) / 2, "medium", `${exp.list.length} ${lang === "fr" ? "périodes datées" : "dated periods"}`);

  const edu = parseEducation(parts.get("education") ?? []);
  if (edu.length) set("education", edu, "medium", (parts.get("education") ?? [""])[0]);

  return { lang, fields, confidence, evidence, empty: false };
}
