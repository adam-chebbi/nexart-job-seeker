// Shapes returned by the Rust core (src-tauri/src). Field names are the
// camelCase serde names; keep in step with the Rust structs.

export type Country = "TN" | "FR";

export interface AppInfo { version: string; dataDir: string; onboarded: boolean }

export interface Area { code: string; name: string; parent: string | null; lat: number; lon: number }
export interface GeoAreas { regions: Area[]; areas: Area[] }

export interface Experience { title: string; company: string; start: string; end: string; place?: string }
export interface Education { degree: string; school: string; year: string }

/** The profile setting. Also read by Rust as classify::Targets and outreach::Me. */
export interface Profile {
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
  language: "fr" | "en";
  cvFile: string | null;
  country: Country | "";
  regions: string[];
  delegations: string[];
  targetSectors: string[];
  targetRoles: string[];
  contracts: string[];
  remote: boolean;
}

export interface Company {
  id: number; name: string; legalId: string | null; legalIdKind: string | null; sector: string | null; sectorCode: string | null;
  size: string | null; activity: string | null; kind: string; country: string; region: string | null; governorate: string | null;
  delegation: string | null; city: string | null; address: string | null; postcode: string | null; lat: number | null; lon: number | null;
  website: string | null; domain: string | null; phone: string | null; email: string | null; linkedin: string | null; description: string | null;
  hiring: boolean; careersUrl: string | null; score: number; status: string; optedOut: boolean; notes: string; enrichedAt: number | null;
  classifiedBy: string | null; created: number; updated: number; emails: number; jobs: number;
}
export interface Contact { id: number; companyId: number | null; name: string; role: string; roleKind: string; email: string | null; emailKind: string | null; phone: string | null; linkedin: string | null; optedOut: boolean; created: number }
export interface Job {
  id: number; companyId: number | null; companyName: string; title: string; location: string | null; country: string | null; region: string | null;
  contract: string | null; remote: string | null; url: string | null; postedAt: number | null; description: string | null; salary: string | null;
  contactEmail: string | null; sourceId: string; externalId: string | null; matchScore: number; status: string; created: number;
}
export interface Tender { id: number; buyer: string; title: string; reference: string | null; deadline: number | null; url: string | null; country: string | null; region: string | null; category: string | null; amount: string | null; publishedAt: number | null; sourceId: string; externalId: string | null; created: number }
export interface Signal { id: number; title: string; url: string; summary: string | null; kind: string; publishedAt: number | null; country: string | null; companyId: number | null; sourceId: string; created: number }
export interface Evidence { field: string; value: string; sourceId: string; sourceName: string; url: string; extractedAt: number; snippet: string | null }
export interface HistoryRow { id: number; entity: string; entityId: number; entityName: string; field: string; old: string | null; new: string | null; at: number; sourceId: string }
export interface AuditRow { id: number; at: number; actor: string; action: string; detail: string }
export interface Overview {
  companies: number; withEmail: number; withHrEmail: number; hiring: number; contacts: number; executives: number; jobs: number; jobsWeek: number;
  tenders: number; signals: number; sent: number; replied: number; interviews: number; toReview: number; queued: number; changesWeek: number;
  bySector: [string, number][]; byArea: [string, number][]; sentByDay: [string, number][];
}

export interface CompanyFilter {
  q: string; country?: string | null; regions: string[]; delegations: string[]; sectors: string[]; sizes: string[]; kinds: string[]; statuses: string[];
  contact: "" | "any" | "email" | "hr" | "decision"; hiring: boolean; minScore: number; bbox?: [number, number, number, number] | null; withCoords: boolean; sort: string; limit: number; offset: number;
}
export interface JobFilter { q: string; country?: string | null; regions: string[]; contracts: string[]; days: number; statuses: string[]; limit: number; offset: number }
export interface Page<T> { rows: T[]; total: number }
export interface Pin { id: number; name: string; lat: number; lon: number; score: number; status: string; sector: string | null; hr: boolean }
export interface CompanyDetail { company: Company; contacts: Contact[]; jobs: Job[]; signals: Signal[]; evidence: Evidence[]; history: HistoryRow[]; messages: Message[]; score: number; reasons: string[] }
export interface Hit { kind: "company" | "job" | "tender" | "contact" | string; id: number; title: string; sub: string; companyId: number | null }

export type Cost = "free-models" | "free-tier" | "local" | "self-hosted" | "paid";
export interface AiChoice { provider: string; model: string }
export interface AiSettings { freeOnly: boolean; chain: AiChoice[]; autoSwitch: boolean; urls: Record<string, string>; saver: "maximum" | "balanced" | "quality"; dailyBudget: number | null }
export interface AiStatus extends AiSettings { keys: Record<string, boolean>; resting: Record<string, [number, string]>; tokensToday: number }
export interface ModelInfo { id: string; name: string; free: boolean; contextLength: number | null }
export interface UsageRow { purpose: string; provider: string; model: string; calls: number; cached: number; tokens: number }

export interface Source {
  id: string; pack: string; kind: string; name: string; description: string; url: string; config: Record<string, unknown>; enabled: boolean; schedule: string;
  permission: string; license: string; collects: string[]; needsKey: boolean; hasKey: boolean; retentionDays: number | null; builtin: boolean;
  lastRun: number | null; nextRun: number | null; lastStatus: string; lastNote: string;
}
export interface SourcePatch { enabled?: boolean; schedule?: string; config?: Record<string, unknown>; name?: string; url?: string }
export interface NewSource { name: string; kind: "crawler" | "rss" | "ckan"; url: string; pack: string; config: Record<string, unknown> }
export interface RunRow { id: number; sourceId: string; started: number; finished: number | null; status: string; found: number; created: number; updated: number; errors: number; note: string }
export interface FieldRule { name: string; selector: string; attr: string | null }
export interface Rules { startUrls: string[]; itemSelector: string; fields: FieldRule[]; nextSelector: string; maxPages: number; render: boolean; mapsTo: "company" | "job" | "tender" | "signal"; kind: string | null }
export interface Preview { allowed: boolean; url: string; html: string; rows: Record<string, string>[] }
export interface Discovered { id: number; url: string; title: string; kind: string; country: string | null; note: string | null; foundBy: string; status: string; created: number }

export interface Campaign { id: number; name: string; lang: "fr" | "en"; subject: string; body: string; followupDays: number; followupBody: string; attachCv: boolean; personalize: "rules" | "ai"; status: string; created: number; counts: Record<string, number> }
export interface Message {
  id: number; campaignId: number | null; companyId: number | null; companyName: string; contactId: number | null; jobId: number | null; toEmail: string; toName: string;
  subject: string; body: string; kind: "first" | "followup"; status: string; reason: string; scheduledAt: number | null; sentAt: number | null; repliedAt: number | null;
  attempts: number; error: string | null; created: number;
}
export interface DraftReport { created: number; skipped: [string, string][] }
export interface SendSettings { enabled: boolean; dailyCap: number; minGapS: number; maxGapS: number; windowStart: number; windowEnd: number; weekdaysOnly: boolean; autoFollowup: boolean; firstSentAt: number | null; nextAt: number | null }
export interface MailAccount { email: string; name: string; smtpHost: string; smtpPort: number; imapHost: string; imapPort: number; username: string }
export interface SenderState { settings: SendSettings; sentToday: number; capToday: number; inWindow: boolean; queued: number; account: MailAccount | null }

export type TaskStatus = "running" | "waiting" | "done" | "failed" | "cancelled";
export interface Task { id: number; kind: string; title: string; step: string; why: string; progress: number | null; status: TaskStatus; started: number; ended: number | null; log: string[]; tokens: number; result: string | null }
export interface Frame { url: string; title: string; image: string; at: number; step: string }
export interface BrowserStatus { found: string | null; running: boolean; visible: boolean; url: string | null }

export type Item =
  | ({ type: "company" } & Partial<Record<string, unknown>> & { name: string })
  | ({ type: "job" } & Partial<Record<string, unknown>> & { title: string })
  | ({ type: "tender" } & Partial<Record<string, unknown>> & { title: string })
  | ({ type: "signal" } & Partial<Record<string, unknown>> & { title: string });
export interface Capture { url: string; items: Item[]; emails: string[]; phones: string[] }
export interface Tally { found: number; created: number; updated: number }

export interface ImportSpec { format: "csv" | "json"; text: string; target: "company" | "job"; country: string; mapping: Record<string, string>; label: string }

export interface Retention { contactsMonths: number; signalsMonths: number; companiesMonths: number; lastRun: number | null }
export interface RetentionReport { contacts: number; signals: number; companies: number; sourceLimited: number }
export interface OptOut { value: string; kind: string; at: number; reason: string }
export interface Found { contacts: [number, string, string, string][]; messages: number }
export interface DeletionRequest { id: number; at: number; subject: string; status: string; doneAt: number | null; result: string }
export interface Consent { id: number; at: number; kind: string; granted: boolean; text: string }
export interface SourceUse { id: string; name: string; permission: string; license: string; enabled: boolean; facts: number; retentionDays: number | null }

export interface Suggestion { subject?: string; headline?: string; summary?: string; highlight?: string[]; addKeywords?: string[]; letter?: string; model?: string; cached?: boolean }

export interface UpdateInfo {
  version: string;
  current: string;
  notes?: string | null;
  date?: string | null;
}

export interface HealthCheck {
  id: string;
  label: string;
  status: "ok" | "warn" | "error";
  detail: string;
  screen?: string | null;
}
export interface ErrorRow {
  id: number;
  at: number;
  area: string;
  message: string;
  detail: string;
  version: string;
}
export interface HealthReport {
  version: string;
  os: string;
  generated: number;
  level: "ok" | "warn" | "error";
  checks: HealthCheck[];
  errors: ErrorRow[];
  lastSession?: string | null;
}
export interface HealthPulse {
  level: "ok" | "warn" | "error";
  problems: string[];
}
