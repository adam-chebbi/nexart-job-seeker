import { describe, expect, it } from "vitest";
import { detectLang, findRange, headerOf, monthsCovered, normPhone, parseCv } from "./parse";

const NOW = new Date(2026, 11, 25);

const CV_FR = `AMIRA BEN SALAH
Développeuse Full Stack React / Node.js
Sousse, Tunisie | +216 22 345 678 | amira.bensalah@gmail.com
linkedin.com/in/amira-bensalah

PROFIL
Développeuse passionnée avec une forte expérience des applications web et mobiles pour des clients en Tunisie et en France.

EXPÉRIENCE PROFESSIONNELLE
Développeuse Full Stack - Vermeg
Mars 2022 - Aujourd'hui
• Conception d'API REST en Node.js
Développeuse Front-end chez Proxym Group
09/2020 – 02/2022
• Applications React pour la banque

FORMATION
Diplôme d'ingénieur en informatique - ENISo, 2020
Baccalauréat Mathématiques, 2015

COMPÉTENCES
Langages : JavaScript, TypeScript, Python
Frameworks : React, Node.js, Express
Outils : Git, Docker, Jira

LANGUES
Arabe : langue maternelle
Français : courant (C1)
Anglais : professionnel (B2)`;

const CV_EN = `John Smith
Data Analyst
Lyon, France
Phone: 06 12 34 56 78 · john.smith@example.org

SUMMARY
Data analyst with 4 years of experience in retail and logistics.

WORK EXPERIENCE
Data Analyst at Decathlon | Jan 2023 - Present
Junior Analyst, Geodis (June 2021 to December 2022)

EDUCATION
MSc Data Science, Université Lyon 1, 2021

SKILLS
SQL; Python; Power BI; Excel

LANGUAGES
English (native), French (fluent)`;

describe("CV reader", () => {
  it("reads a French CV", () => {
    const r = parseCv(CV_FR, NOW);
    expect(r.lang).toBe("fr");
    expect(r.empty).toBe(false);
    expect(r.fields.fullName).toBe("Amira Ben Salah");
    expect(r.confidence.fullName).toBe("high");
    expect(r.fields.headline).toBe("Développeuse Full Stack React / Node.js");
    expect(r.fields.email).toBe("amira.bensalah@gmail.com");
    expect(r.fields.phone).toBe("+21622345678");
    expect(r.fields.city).toBe("Sousse");
    expect(r.fields.linkedin).toBe("https://linkedin.com/in/amira-bensalah");
    expect(r.fields.summary).toMatch(/^Développeuse passionnée/);
    expect(r.fields.skills).toEqual(expect.arrayContaining(["JavaScript", "TypeScript", "React", "Docker"]));
    expect(r.fields.languages).toEqual(["Arabe (langue maternelle)", "Français (courant)", "Anglais (professionnel)"]);
    expect(r.fields.experiences[0]).toMatchObject({ title: "Développeuse Full Stack", company: "Vermeg" });
    expect(r.fields.experiences[1]).toMatchObject({ title: "Développeuse Front-end", company: "Proxym Group" });
    expect(r.fields.yearsExperience).toBeGreaterThanOrEqual(6);
    expect(r.fields.education[0]).toMatchObject({ year: "2020" });
    expect(r.fields.education[0].degree).toMatch(/ingénieur/);
    expect(r.evidence.email).toContain("amira.bensalah@gmail.com");
  });

  it("reads an English CV", () => {
    const r = parseCv(CV_EN, NOW);
    expect(r.lang).toBe("en");
    expect(r.fields.fullName).toBe("John Smith");
    expect(r.fields.headline).toBe("Data Analyst");
    expect(r.fields.city).toBe("Lyon");
    expect(r.fields.phone).toBe("+33612345678");
    expect(r.fields.yearsExperience).toBe(4);
    expect(r.confidence.yearsExperience).toBe("high");
    expect(r.fields.skills).toEqual(["SQL", "Python", "Power BI", "Excel"]);
    expect(r.fields.languages[0]).toBe("English (native)");
    expect(r.fields.experiences[0]).toMatchObject({ title: "Data Analyst", company: "Decathlon" });
    expect(r.fields.experiences[1]).toMatchObject({ title: "Junior Analyst", company: "Geodis" });
    expect(r.fields.education[0].degree).toBe("MSc Data Science");
  });

  it("flags a scanned CV with no text", () => {
    expect(parseCv("  \n Page 1 \n").empty).toBe(true);
  });

  it("knows headers in both languages", () => {
    expect(headerOf("Expériences professionnelles :")).toBe("experience");
    expect(headerOf("CENTRES D'INTÉRÊT")).toBe("interests");
    expect(headerOf("Technical Skills")).toBe("skills");
    expect(headerOf("J'ai travaillé sur des projets variés pendant cinq ans")).toBe(null);
  });

  it("reads date ranges and merges overlaps", () => {
    const a = findRange("Sept. 2019 – juin 2021", NOW)!;
    expect(a.to - a.from).toBe(21);
    const b = findRange("depuis janvier 2024", NOW)!;
    expect(b.end).toBe("present");
    expect(monthsCovered([{ from: 0, to: 11 }, { from: 6, to: 17 }, { from: 30, to: 35 }])).toBe(24);
  });

  it("normalizes phone numbers", () => {
    expect(normPhone("06 12 34 56 78")).toBe("+33612345678");
    expect(normPhone("+33 (0)6 12 34 56 78")).toBe("+33612345678");
    expect(normPhone("98 123 456")).toBe("+21698123456");
    expect(normPhone("00216 71 000 000")).toBe("+21671000000");
  });

  it("detects language from common words", () => {
    expect(detectLang("Responsable de la gestion des projets et des équipes")).toBe("fr");
    expect(detectLang("Responsible for the management of projects and teams")).toBe("en");
  });
});
