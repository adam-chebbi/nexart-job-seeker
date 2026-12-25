// Labels for codes stored by the core. English, translated where shown
// (i18n.test.ts reads this file).
export const STATUS_LABEL: Record<string, string> = { new: "New", target: "Target", applied: "Applied", replied: "Replied", interview: "Interview", offer: "Offer", rejected: "Not now", excluded: "Excluded" };
export const KIND_LABEL: Record<string, string> = { company: "Company", public_body: "Public body", startup: "Startup", investor: "Investor", recruiter: "Recruitment agency", other: "Other" };
export const ROLE_LABEL: Record<string, string> = { hr: "HR", recruiter: "Recruiter", founder: "Founder", executive: "Executive", manager: "Hiring manager", other: "Contact" };
export const MESSAGE_STATUS: Record<string, string> = { draft: "To review", approved: "Queued", sent: "Sent", replied: "Replied", bounced: "Bounced", failed: "Failed", skipped: "Skipped" };
export const SCHEDULE_LABEL: Record<string, string> = { off: "Manual only", daily: "Daily", weekly: "Weekly", monthly: "Monthly" };
export const PERMISSION_LABEL: Record<string, string> = { "open-license": "Open data license", "api-terms": "Official API, under its terms", robots: "Public pages, where robots.txt allows", assisted: "Assisted: you open it yourself", user: "Data you bring" };
export const COLLECTS_LABEL: Record<string, string> = {
  companies: "Companies", contacts: "Contacts", discovery: "New sources", executives: "Decision-makers", "hiring-signals": "Hiring signals", hr: "HR departments", industrial: "Industrial companies",
  investors: "Investors", jobs: "Job offers", "market-intelligence": "Market intelligence", news: "News", "professional-contacts": "Professional contacts", "public-institutions": "Public institutions",
  recruiters: "Recruiters", startups: "Startups", tenders: "Public tenders",
};
export const SOURCE_KIND_LABEL: Record<string, string> = {
  "annuaire-administration": "Official directory", assisted: "Assisted links", boamp: "Tenders API", bodacc: "Legal notices API", wikidata: "Open knowledge graph", gdelt: "Worldwide news monitor", "web-search": "Web search", ckan: "Open data portal (CKAN)", crawler: "Website crawler", "france-travail": "Official jobs API", import: "Manual import",
  monitor: "Change monitoring", osm: "OpenStreetMap", places: "Google Places", "recherche-entreprises": "Company register API", rss: "News feeds", udata: "Open data portal", "web-enrich": "Website enrichment",
};
export const SIGNAL_LABEL: Record<string, string> = { hiring: "Hiring", funding: "Funding", expansion: "Expansion", tender: "Tender", risk: "Warning", news: "News" };
/** Why-score reason codes from classify.rs. */
export const REASON_LABEL: Record<string, string> = {
  "sector:match": "In a sector you target",
  "place:delegation": "In your delegation or commune",
  "place:region": "In your area",
  "contact:hr": "HR email known",
  "contact:email": "An email is known",
  "contact:phone": "A phone number is known",
  "contact:decision": "A decision-maker is named",
  "risk:signal": "Insolvency or layoffs reported this year",
  "hiring:jobs": "Has open job offers",
  "hiring:signal": "Recently said it is hiring",
  "size:hires": "Big enough to hire",
  "text:skills": "Its activity mentions your skills",
  "text:roles": "Its activity mentions your target roles",
};

export { ScoreBadge } from "./ScoreBadge";
export const RUN_STATUS: Record<string, string> = { ok: "Done", error: "Failed", cancelled: "Stopped" };
export const DISCOVERED_STATUS: Record<string, string> = { new: "New", kept: "Kept", ignored: "Ignored" };
