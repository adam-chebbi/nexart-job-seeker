// App state shared by screens. Data itself lives in the Rust core (SQLite);
// this store keeps navigation, the profile, live activity and a version
// number that screens watch to reload after background work finishes.

import { create } from "zustand";
import { api, on, type AiStatus, type AppInfo, type Frame, type HealthPulse, type Profile, type Task } from "./backend";
import { applyLang, getLang, type Lang } from "./i18n";

export type Screen =
  | "today" | "monitor" | "health"
  | "companies" | "jobs" | "market"
  | "outreach" | "tailor"
  | "sources" | "builder" | "dataio"
  | "settings" | "compliance" | "usage";

export function emptyProfile(): Profile {
  return {
    fullName: "", email: "", phone: "", city: "", linkedin: "", headline: "", summary: "", skills: [], languages: [], yearsExperience: 0,
    experiences: [], education: [], language: getLang(), cvFile: null, country: "", regions: [], delegations: [], targetSectors: [], targetRoles: [], contracts: [], remote: false,
  };
}

interface State {
  info: AppInfo | null;
  profile: Profile;
  screen: Screen;
  /** Optional argument for the screen (e.g. a source id for the builder). */
  arg: string | null;
  company: number | null;
  tasks: Task[];
  paused: boolean;
  frame: Frame | null;
  ai: AiStatus | null;
  lang: Lang;
  dataVersion: number;
  /** Health monitor: overall level and the problems, refreshed by the core. */
  health: HealthPulse;
  refreshHealth(): Promise<void>;
  boot(): Promise<void>;
  go(screen: Screen, arg?: string | null): void;
  openCompany(id: number | null): void;
  setProfile(p: Profile): Promise<void>;
  setPaused(p: boolean): Promise<void>;
  refreshAi(): Promise<void>;
  setLang(l: Lang): void;
  bump(): void;
}

let unlisten: (() => void)[] = [];

export const useStore = create<State>((set, get) => ({
  info: null,
  profile: emptyProfile(),
  screen: "today",
  arg: null,
  company: null,
  tasks: [],
  paused: false,
  frame: null,
  ai: null,
  lang: getLang(),
  dataVersion: 0,
  health: { level: "ok", problems: [] },

  async refreshHealth() {
    try {
      const r = await api.healthReport();
      const problems = r.checks.filter((c) => c.status !== "ok").map((c) => `${c.label}: ${c.detail}`);
      if (r.lastSession) problems.unshift(r.lastSession);
      set({ health: { level: r.lastSession && r.level === "ok" ? "warn" : r.level, problems } });
    } catch {
      /* the next pulse will try again */
    }
  },

  async boot() {
    const [info, profile, tasks, paused, ai] = await Promise.all([api.appInfo(), api.profileGet(), api.activityList(), api.activityState(), api.aiStatus()]);
    set({ info, profile: { ...emptyProfile(), ...(profile ?? {}) }, tasks, paused, ai });
    window.setTimeout(() => void get().refreshHealth(), 4000);
    unlisten.forEach((u) => u());
    unlisten = await Promise.all([
      on<Task>("activity", (task) => {
        const list = get().tasks;
        const i = list.findIndex((x) => x.id === task.id);
        const next = i >= 0 ? list.map((x) => (x.id === task.id ? task : x)) : [task, ...list].slice(0, 200);
        const finished = i >= 0 && list[i].status !== task.status && task.status !== "running" && task.status !== "waiting";
        set({ tasks: next, ...(finished ? { dataVersion: get().dataVersion + 1 } : {}) });
      }),
      on<Frame>("browser-frame", (frame) => set({ frame })),
      on<null>("tray-pause", () => void get().setPaused(!get().paused)),
      on<HealthPulse>("health", (health) => set({ health })),
    ]);
  },

  go(screen, arg = null) {
    set({ screen, arg });
  },
  openCompany(id) {
    set({ company: id });
  },
  async setProfile(p) {
    await api.profileSave(p);
    set({ profile: p, dataVersion: get().dataVersion + 1 });
  },
  async setPaused(p) {
    const v = await api.activityPause(p);
    set({ paused: v });
  },
  async refreshAi() {
    set({ ai: await api.aiStatus() });
  },
  setLang(l) {
    applyLang(l);
    set({ lang: l });
  },
  bump() {
    set({ dataVersion: get().dataVersion + 1 });
  },
}));

export const running = (tasks: Task[]) => tasks.filter((x) => x.status === "running" || x.status === "waiting");
