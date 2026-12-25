// The only door to the Rust core. Every screen calls `api.*`; nothing else
// imports @tauri-apps/api. Outside Tauri (a plain browser during design work)
// calls fall back to an empty preview backend so screens still render.

import type * as T from "./types";
export type * from "./types";

type Args = Record<string, unknown>;

export const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function call<R>(cmd: string, args: Args = {}): Promise<R> {
  if (!inTauri) return preview(cmd, args) as R;
  const { invoke } = await import("@tauri-apps/api/core");
  try {
    return await invoke<R>(cmd, args);
  } catch (e) {
    throw new Error(typeof e === "string" ? e : e instanceof Error ? e.message : JSON.stringify(e));
  }
}

/** Subscribe to an event from the core. Returns an unsubscribe function. */
export async function on<P>(event: string, fn: (payload: P) => void): Promise<() => void> {
  if (!inTauri) return () => {};
  const { listen } = await import("@tauri-apps/api/event");
  return listen<P>(event, (e) => fn(e.payload));
}

export const api = {
  appInfo: () => call<T.AppInfo>("app_info"),
  profileGet: () => call<Partial<T.Profile> | null>("profile_get"),
  profileSave: (profile: T.Profile) => call<void>("profile_save", { profile }),
  onboardingGet: () => call<Record<string, unknown> | null>("onboarding_get"),
  onboardingSave: (state: Record<string, unknown>) => call<void>("onboarding_save", { state }),
  onboardingFinish: (country: T.Country, startNow: boolean) => call<void>("onboarding_finish", { country, startNow }),
  cvStore: (name: string, data: string) => call<string>("cv_store", { name, data }),
  cvRefine: (text: string) => call<Partial<T.Profile>>("cv_refine", { text }),

  geoAreas: (country: T.Country) => call<T.GeoAreas>("geo_areas", { country }),
  geoPlaces: (country: T.Country, area: string) => call<string[]>("geo_places", { country, area }),

  aiStatus: () => call<T.AiStatus>("ai_status"),
  aiSave: (settings: T.AiSettings) => call<T.AiStatus>("ai_save", { settings }),
  aiSetKey: (provider: string, key: string) => call<T.AiStatus>("ai_set_key", { provider, key }),
  aiForgetKey: (provider: string) => call<T.AiStatus>("ai_forget_key", { provider }),
  aiModels: (provider: string) => call<T.ModelInfo[]>("ai_models", { provider }),
  aiTest: (provider: string, model: string) => call<number>("ai_test", { provider, model }),
  aiDetectLocal: () => call<[string, string[]][]>("ai_detect_local"),
  aiUsage: (days: number) => call<T.UsageRow[]>("ai_usage", { days }),
  aiClassify: () => call<number>("ai_classify"),
  aiSuggest: (companyId: number, jobId: number | null, lang: string, fresh: boolean) => call<T.Suggestion>("ai_suggest", { companyId, jobId, lang, fresh }),

  sourcesList: () => call<T.Source[]>("sources_list"),
  sourceUpdate: (id: string, patch: T.SourcePatch) => call<T.Source>("source_update", { id, patch }),
  sourceAdd: (source: T.NewSource) => call<T.Source>("source_add", { source }),
  sourceRemove: (id: string) => call<void>("source_remove", { id }),
  sourceSetKey: (id: string, secret: string) => call<T.Source>("source_set_key", { id, secret }),
  sourceRun: (id: string) => call<number | null>("source_run", { id }),
  sourceRuns: (id: string | null) => call<T.RunRow[]>("source_runs", { id }),
  sourceLinks: (id: string) => call<[string, string][]>("source_links", { id }),
  scraperPreview: (url: string, rules: T.Rules | null, render: boolean) => call<T.Preview>("scraper_preview", { url, rules, render }),
  discoveredList: () => call<T.Discovered[]>("discovered_list"),
  discoveredSet: (id: number, status: string) => call<void>("discovered_set", { id, status }),

  overview: () => call<T.Overview>("overview"),
  companiesList: (filter: T.CompanyFilter) => call<T.Page<T.Company>>("companies_list", { filter }),
  companiesPins: (filter: T.CompanyFilter) => call<T.Pin[]>("companies_pins", { filter }),
  companyGet: (id: number) => call<T.CompanyDetail>("company_get", { id }),
  companyUpdate: (id: number, patch: { status?: string; notes?: string; sector?: string }) => call<void>("company_update", { id, patch }),
  companiesSetStatus: (ids: number[], status: string) => call<void>("companies_set_status", { ids, status }),
  jobsList: (filter: T.JobFilter) => call<T.Page<T.Job>>("jobs_list", { filter }),
  jobSetStatus: (id: number, status: string) => call<void>("job_set_status", { id, status }),
  tendersList: (q: string) => call<T.Tender[]>("tenders_list", { q }),
  signalsList: (kind: string | null) => call<T.Signal[]>("signals_list", { kind }),
  historyList: () => call<T.HistoryRow[]>("history_list"),
  searchGlobal: (q: string) => call<T.Hit[]>("search_global", { q }),

  campaignsList: () => call<T.Campaign[]>("campaigns_list"),
  campaignSave: (campaign: T.Campaign) => call<number>("campaign_save", { campaign }),
  campaignDelete: (id: number) => call<void>("campaign_delete", { id }),
  campaignDraft: (campaignId: number, companyIds: number[], jobIds: number[]) => call<T.DraftReport>("campaign_draft", { campaignId, companyIds, jobIds }),
  messagesList: (status: string | null, campaignId: number | null) => call<T.Message[]>("messages_list", { status, campaignId }),
  messageUpdate: (id: number, subject: string, body: string) => call<void>("message_update", { id, subject, body }),
  messagesSetStatus: (ids: number[], status: string) => call<number>("messages_set_status", { ids, status }),
  senderGet: () => call<T.SenderState>("sender_get"),
  senderSave: (settings: T.SendSettings) => call<T.SenderState>("sender_save", { settings }),
  mailConnect: (account: T.MailAccount, password: string) => call<void>("mail_connect", { account, password }),
  mailDisconnect: () => call<void>("mail_disconnect"),
  mailCheckNow: () => call<void>("mail_check_now"),

  activityList: () => call<T.Task[]>("activity_list"),
  activityCancel: (id: number | null) => call<void>("activity_cancel", { id }),
  activityPause: (paused: boolean) => call<boolean>("activity_pause", { paused }),
  activityState: () => call<boolean>("activity_state"),
  activityClear: () => call<void>("activity_clear"),

  browserStatus: () => call<T.BrowserStatus>("browser_status"),
  browserOpen: (url: string, visible: boolean) => call<void>("browser_open", { url, visible }),
  browserShow: () => call<void>("browser_show"),
  browserClose: () => call<void>("browser_close"),
  browserWatch: (on: boolean) => call<void>("browser_watch", { on }),
  browserCapture: () => call<T.Capture>("browser_capture"),
  captureSave: (url: string, items: T.Item[]) => call<T.Tally>("capture_save", { url, items }),

  exportData: (kind: string, filter: T.CompanyFilter, format: string, path: string) => call<number>("export_data", { kind, filter, format, path }),
  importColumns: (format: string, text: string) => call<string[]>("import_columns", { format, text }),
  importData: (spec: T.ImportSpec) => call<T.Tally>("import_data", { spec }),

  complianceSources: () => call<T.SourceUse[]>("compliance_sources"),
  optoutsList: () => call<T.OptOut[]>("optouts_list"),
  optoutAdd: (value: string, reason: string) => call<void>("optout_add", { value, reason }),
  deletionFind: (subject: string) => call<T.Found>("deletion_find", { subject }),
  deletionExecute: (subject: string) => call<string>("deletion_execute", { subject }),
  deletionRequests: () => call<T.DeletionRequest[]>("deletion_requests"),
  personalExport: (subject: string, path: string) => call<void>("personal_export", { subject, path }),
  retentionGet: () => call<T.Retention>("retention_get"),
  retentionSave: (retention: T.Retention) => call<void>("retention_save", { retention }),
  retentionRun: () => call<T.RetentionReport>("retention_run"),
  consentsList: () => call<T.Consent[]>("consents_list"),
  consentRecord: (kind: string, granted: boolean, text: string) => call<void>("consent_record", { kind, granted, text }),
  auditList: () => call<T.AuditRow[]>("audit_list"),
  deleteEverything: (typed: string) => call<void>("delete_everything", { typed }),
  revealData: () => call<void>("reveal_data"),
  healthReport: () => call<T.HealthReport>("health_report"),
  errorLog: (area: string, message: string, detail = "") => call<void>("error_log", { area, message, detail }),
  errorsClear: () => call<void>("errors_clear"),
  healthDismissSession: () => call<void>("health_dismiss_session"),
  updateCheck: () => call<T.UpdateInfo | null>("update_check"),
  updateInstall: () => call<void>("update_install"),
  updateAutoGet: () => call<boolean>("update_auto_get"),
  updateAutoSet: (on: boolean) => call<void>("update_auto_set", { on }),
  traySet: (keep: boolean, labels: [string, string, string]) => call<void>("tray_set", { keep, labels }),
};

// ---------- file dialogs and links ----------

export async function openExternal(url: string) {
  if (!inTauri) return void window.open(url, "_blank", "noopener");
  const { openUrl } = await import("@tauri-apps/plugin-opener");
  await openUrl(url);
}

export async function saveDialog(defaultPath: string, ext: string): Promise<string | null> {
  if (!inTauri) return null;
  const { save } = await import("@tauri-apps/plugin-dialog");
  return save({ defaultPath, filters: [{ name: ext.toUpperCase(), extensions: [ext] }] });
}

// ---------- preview backend (plain browser only) ----------

const emptyFilterCalls = new Set(["companies_list", "jobs_list"]);

function preview(cmd: string, args: Args): unknown {
  if (emptyFilterCalls.has(cmd)) return { rows: [], total: 0 };
  switch (cmd) {
    case "health_report":
      return { version: "preview", os: "browser", generated: Date.now(), level: "ok", checks: [], errors: [], lastSession: null };
    case "app_info":
      return { version: "preview", dataDir: "(browser preview)", onboarded: localStorage.getItem("nexart-js:preview-onboarded") === "1" };
    case "onboarding_finish":
      localStorage.setItem("nexart-js:preview-onboarded", "1");
      return null;
    case "profile_get":
      return JSON.parse(localStorage.getItem("nexart-js:preview-profile") ?? "null");
    case "profile_save":
      localStorage.setItem("nexart-js:preview-profile", JSON.stringify(args.profile));
      return null;
    case "geo_areas":
      return args.country === "FR"
        ? { regions: [{ code: "11", name: "Île-de-France", parent: null, lat: 48.85, lon: 2.35 }], areas: [{ code: "75", name: "Paris", parent: "11", lat: 48.85, lon: 2.35 }] }
        : { regions: [], areas: [{ code: "TN-11", name: "Tunis", parent: null, lat: 36.8, lon: 10.18 }, { code: "TN-51", name: "Sousse", parent: null, lat: 35.82, lon: 10.63 }] };
    case "ai_status":
      return { freeOnly: true, chain: [], autoSwitch: true, urls: {}, saver: "balanced", dailyBudget: null, keys: {}, resting: {}, tokensToday: 0 };
    case "sender_get":
      return { settings: { enabled: false, dailyCap: 25, minGapS: 120, maxGapS: 420, windowStart: 510, windowEnd: 1050, weekdaysOnly: true, autoFollowup: false, firstSentAt: null, nextAt: null }, sentToday: 0, capToday: 12, inWindow: false, queued: 0, account: null };
    case "retention_get":
      return { contactsMonths: 12, signalsMonths: 12, companiesMonths: 24, lastRun: null };
    case "overview":
      return { companies: 0, withEmail: 0, withHrEmail: 0, hiring: 0, contacts: 0, executives: 0, jobs: 0, jobsWeek: 0, tenders: 0, signals: 0, sent: 0, replied: 0, interviews: 0, toReview: 0, queued: 0, changesWeek: 0, bySector: [], byArea: [], sentByDay: [] };
    case "browser_status":
      return { found: null, running: false, visible: false, url: null };
    case "activity_state":
      return false;
    default:
      return cmd.endsWith("_list") || cmd.endsWith("s_list") || cmd === "sources_list" || cmd === "search_global" || cmd === "ai_usage" || cmd === "companies_pins" ? [] : null;
  }
}
