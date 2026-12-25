import { useEffect, useMemo, useRef, useState } from "react";
import { api, type Hit } from "../backend";
import { ConfirmHost, Icon, Modal, Overlay, Tabs, ToastHost, useFocusTrap } from "../design/kit";
import { t, tn } from "../i18n";
import { running, useStore, type Screen } from "../store";
import { Wordmark, setTheme, useTheme } from "../ui/brand";
import { ErrorBoundary } from "../ui/ErrorBoundary";
import { UpdatePopup } from "../ui/UpdatePopup";
import { NAV, PLACES, navLabel, placeOf, type Place } from "./nav";
import { SHORTCUTS } from "./shortcuts";
import { TodayScreen } from "./Today";
import { MonitorScreen } from "./Monitor";
import { CompaniesScreen } from "./Companies";
import { CompanyDrawer } from "./CompanyDrawer";
import { JobsScreen } from "./Jobs";
import { MarketScreen } from "./Market";
import { OutreachScreen } from "./Outreach";
import { TailorScreen } from "./Tailor";
import { SourcesScreen } from "./Sources";
import { BuilderScreen } from "./Builder";
import { DataScreen } from "./DataIO";
import { SettingsScreen } from "./Settings";
import { ComplianceScreen } from "./Compliance";
import { UsageScreen } from "./Usage";
import { HealthScreen } from "./Health";

const COLLAPSE_KEY = "nexart-js:sidebar";

function typing(e: KeyboardEvent) {
  const el = e.target as HTMLElement | null;
  return !!el && (el.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(el.tagName));
}

function useSidebar() {
  const [chosen, setChosen] = useState<boolean | null>(() => {
    const v = localStorage.getItem(COLLAPSE_KEY);
    return v === null ? null : v === "1";
  });
  const [small, setSmall] = useState(() => window.innerWidth < 1100);
  useEffect(() => {
    const f = () => setSmall(window.innerWidth < 1100);
    window.addEventListener("resize", f);
    return () => window.removeEventListener("resize", f);
  }, []);
  const collapsed = chosen ?? small;
  return {
    collapsed,
    toggle: () => {
      setChosen(!collapsed);
      localStorage.setItem(COLLAPSE_KEY, collapsed ? "0" : "1");
    },
  };
}

export function Shell() {
  const { screen, go, company, openCompany, tasks, paused, setPaused } = useStore();
  const [palette, setPalette] = useState(false);
  const [keys, setKeys] = useState(false);
  const sidebar = useSidebar();
  const place = placeOf(screen);
  const last = useRef<Partial<Record<Place, Screen>>>({});
  last.current[place] = screen;
  const goPlace = (p: Place) => go(last.current[p] ?? PLACES.find((x) => x.id === p)!.screens[0]);
  const live = running(tasks).length;
  const [toReview, setToReview] = useState(0);
  const dataVersion = useStore((s) => s.dataVersion);
  useEffect(() => {
    api.overview().then((o) => setToReview(o?.toReview ?? 0)).catch(() => {});
  }, [dataVersion, screen]);
  const counts: Partial<Record<Screen, number>> = { outreach: toReview, monitor: live };

  const handlers = useRef({ goPlace, toggle: sidebar.toggle, paused, setPaused });
  handlers.current = { goPlace, toggle: sidebar.toggle, paused, setPaused };
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const k = e.key.toLowerCase();
      if ((e.ctrlKey || e.metaKey) && k === "k") {
        e.preventDefault();
        setPalette((p) => !p);
      } else if ((e.ctrlKey || e.metaKey) && !e.shiftKey && k === "b") {
        e.preventDefault();
        handlers.current.toggle();
      } else if ((e.ctrlKey || e.metaKey) && e.shiftKey && k === "p") {
        e.preventDefault();
        void handlers.current.setPaused(!handlers.current.paused);
      } else if ((e.key === "?" && !typing(e)) || e.key === "F1") {
        e.preventDefault();
        setKeys(true);
      } else if (e.altKey && !e.ctrlKey) {
        const p = PLACES.find((x) => x.key === e.key);
        if (p) {
          e.preventDefault();
          handlers.current.goPlace(p.id);
        }
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  return (
    <div className={`shell ${sidebar.collapsed ? "collapsed" : ""}`}>
      <a className="skip-link" href="#main">
        {t("Skip to content")}
      </a>
      <TopBar onSearch={() => setPalette(true)} />
      <nav className="sidebar" aria-label={t("Main")}>
        {PLACES.map((p) => {
          const n = p.screens.reduce((s, x) => s + (x === "monitor" ? 0 : (counts[x] ?? 0)), 0);
          return (
            <button
              key={p.id}
              className={`nav ${place === p.id ? "on" : ""}`}
              aria-current={place === p.id ? "page" : undefined}
              aria-label={sidebar.collapsed ? t(p.label) : undefined}
              onClick={() => goPlace(p.id)}
              data-tip={sidebar.collapsed ? `${t(p.label)} · Alt+${p.key}` : undefined}
              title={sidebar.collapsed ? undefined : `Alt+${p.key}`}
            >
              <span className="nav-label">
                <Icon name={p.icon} size={18} />
                <span className="nav-text">{t(p.label)}</span>
              </span>
              {n > 0 && (
                <span className="badge" aria-label={t("{n} waiting", { n })}>
                  {n}
                </span>
              )}
            </button>
          );
        })}
        <div className="sidebar-foot">
          <AutomationSwitch />
          <button className="btn btn-ghost btn-small btn-icon collapse-btn" onClick={sidebar.toggle} aria-label={sidebar.collapsed ? t("Show the menu labels") : t("Fold the menu")} aria-expanded={!sidebar.collapsed} data-tip={`${sidebar.collapsed ? t("Show the menu labels") : t("Fold the menu")} · Ctrl+B`}>
            <Icon name={sidebar.collapsed ? "expand" : "collapse"} />
          </button>
        </div>
      </nav>

      <main className="main" id="main">
        <PlaceBar place={place} screen={screen} counts={counts} />
        <ErrorBoundary key={screen}>
          {screen === "today" && <TodayScreen />}
          {screen === "monitor" && <MonitorScreen />}
          {screen === "companies" && <CompaniesScreen />}
          {screen === "jobs" && <JobsScreen />}
          {screen === "market" && <MarketScreen />}
          {screen === "outreach" && <OutreachScreen />}
          {screen === "tailor" && <TailorScreen />}
          {screen === "sources" && <SourcesScreen />}
          {screen === "builder" && <BuilderScreen />}
          {screen === "dataio" && <DataScreen />}
          {screen === "settings" && <SettingsScreen />}
          {screen === "compliance" && <ComplianceScreen />}
          {screen === "usage" && <UsageScreen />}
          {screen === "health" && <HealthScreen />}
        </ErrorBoundary>
        {company != null && (
          <ErrorBoundary key={`c${company}`}>
            <CompanyDrawer id={company} onClose={() => openCompany(null)} />
          </ErrorBoundary>
        )}
      </main>

      <StatusBar />
      <ToastHost />
      <UpdatePopup />
      {palette && <Palette onClose={() => setPalette(false)} onKeys={() => setKeys(true)} />}
      {keys && <ShortcutsHelp onClose={() => setKeys(false)} />}
      <ConfirmHost />
    </div>
  );
}

/** One switch for every automatic job: collection, enrichment, sending. */
function AutomationSwitch() {
  const { paused, setPaused } = useStore();
  return (
    <button className={`btn btn-small ${paused ? "btn-primary" : "btn-ghost"} automation-switch`} onClick={() => void setPaused(!paused)} data-tip={`${paused ? t("Resume automation") : t("Pause all automation")} · Ctrl+Shift+P`} aria-pressed={paused}>
      <Icon name={paused ? "play" : "pause"} size={14} />
      <span className="nav-text">{paused ? t("Resume automation") : t("Pause automation")}</span>
    </button>
  );
}

function PlaceBar({ place, screen, counts }: { place: Place; screen: Screen; counts: Partial<Record<Screen, number>> }) {
  const go = useStore((s) => s.go);
  const p = PLACES.find((x) => x.id === place)!;
  const items = p.screens.map((id) => ({ id, label: t(navLabel(id)), count: counts[id], tone: id === "monitor" ? ("quiet" as const) : ("needs" as const) }));
  return (
    <div className="place-bar">
      <Tabs items={items} value={screen} onChange={go} label={t(p.label)} />
    </div>
  );
}

function TopBar({ onSearch }: { onSearch(): void }) {
  const theme = useTheme();
  const { lang, setLang, profile } = useStore();
  return (
    <header className="topbar">
      <div className="topbar-brand">
        <Wordmark height={18} />
        <span className="hq">{t("JOBS")}</span>
      </div>
      <button className="ask-bar" onClick={onSearch}>
        <Icon name="search" />
        <span className="truncate">{t("Search companies, jobs, contacts, or jump anywhere…")}</span>
        <kbd>Ctrl K</kbd>
      </button>
      <div className="topbar-tools">
        {profile.country && (
          <span className="pill" title={t("Country pack")}>
            {profile.country === "TN" ? t("Tunisia") : t("France")}
          </span>
        )}
        <button className="btn btn-ghost btn-small" onClick={() => setLang(lang === "fr" ? "en" : "fr")} aria-label={lang === "fr" ? "Switch to English" : "Passer en français"} title={lang === "fr" ? "English" : "Français"}>
          {lang === "fr" ? "EN" : "FR"}
        </button>
        <button className="btn btn-ghost btn-small btn-icon" onClick={() => setTheme(theme === "dark" ? "light" : "dark")} aria-label={theme === "dark" ? t("Switch to the light theme") : t("Switch to the dark theme")} data-tip={theme === "dark" ? t("Switch to the light theme") : t("Switch to the dark theme")}>
          <Icon name={theme === "dark" ? "sun" : "moon"} />
        </button>
      </div>
    </header>
  );
}

/** What the app is doing right now, always visible. */
function StatusBar() {
  const { tasks, paused, go, health } = useStore();
  const now = running(tasks);
  const top = now[0];
  return (
    <footer className="statusbar" aria-live="polite">
      {paused ? (
        <>
          <span className="dot needs" aria-hidden />
          <span>{t("Automation is paused. Nothing is collected or sent until you resume.")}</span>
        </>
      ) : top ? (
        <>
          <span className="dot working" aria-hidden />
          <span>
            <strong>{top.title}</strong> · {top.step}
            {now.length > 1 ? ` · ${tn(now.length - 1, "{n} more task", "{n} more tasks")}` : ""}
          </span>
          {top.progress != null && <span className="status-progress" style={{ ["--p" as string]: `${Math.round(top.progress * 100)}%` }} aria-hidden />}
        </>
      ) : (
        <>
          <span className="dot done" aria-hidden />
          <span className="muted">{t("Idle. Scheduled collection runs on its own; you can watch it here.")}</span>
        </>
      )}
      <button
        className={`btn btn-ghost btn-small status-health health-${health.level}`}
        onClick={() => go("health")}
        data-tip={health.problems[0] ?? t("Everything works")}
        aria-label={health.level === "ok" ? t("Health: everything works") : tn(health.problems.length, "Health: {n} problem", "Health: {n} problems")}
      >
        <span className={`dot ${health.level === "ok" ? "done" : health.level === "warn" ? "warn" : "failed"}`} aria-hidden />
        {health.level === "ok" ? t("Healthy") : tn(health.problems.length, "{n} problem", "{n} problems")}
      </button>
      <button className="btn btn-ghost btn-small status-open" onClick={() => go("monitor")}>
        <Icon name="activity" size={14} /> {t("Live activity")}
      </button>
    </footer>
  );
}

interface Command {
  label: string;
  hint: string;
  run(): void;
}

const HIT_LABEL: Record<string, string> = { company: "Company", contact: "Contact", job: "Job offer", tender: "Tender", signal: "News" };

/** Ctrl+K: search the local database, or jump anywhere. */
function Palette({ onClose, onKeys }: { onClose(): void; onKeys(): void }) {
  const { go, openCompany, setPaused, paused } = useStore();
  const [q, setQ] = useState("");
  const [hits, setHits] = useState<Hit[]>([]);
  const [active, setActive] = useState(0);
  const box = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLInputElement>(null);
  useFocusTrap(box);
  useEffect(() => input.current?.focus(), []);
  useEffect(() => {
    const needle = q.trim();
    if (needle.length < 2) return setHits([]);
    const id = setTimeout(() => api.searchGlobal(needle).then(setHits).catch(() => setHits([])), 140);
    return () => clearTimeout(id);
  }, [q]);

  const commands: Command[] = useMemo(() => {
    const needle = q.trim().toLowerCase();
    const found: Command[] = hits.map((h) => ({
      label: h.sub ? `${h.title} — ${h.sub}` : h.title,
      hint: t(HIT_LABEL[h.kind] ?? "Result"),
      run: () => {
        if (h.companyId != null) openCompany(h.companyId);
        else if (h.kind === "tender" || h.kind === "signal") go("market");
        else if (h.kind === "job") go("jobs");
      },
    }));
    const nav: Command[] = [
      ...NAV.map((n) => ({ label: t(n.label), hint: t("Go to"), run: () => go(n.id) })),
      { label: paused ? t("Resume automation") : t("Pause all automation"), hint: "Ctrl+Shift+P", run: () => void setPaused(!paused) },
      { label: t("Keyboard shortcuts"), hint: "?", run: onKeys },
    ].filter((c) => !needle || c.label.toLowerCase().includes(needle));
    return [...found, ...nav];
  }, [q, hits, go, openCompany, paused, setPaused, onKeys]);

  useEffect(() => setActive(0), [q, hits.length]);
  const run = (c?: Command) => {
    if (!c) return;
    c.run();
    onClose();
  };
  return (
    <Overlay className="overlay-top" onDismiss={onClose}>
      <div ref={box} className="palette" role="dialog" aria-modal="true" aria-label={t("Search or jump")} onMouseDown={(e) => e.stopPropagation()}>
        <input
          ref={input}
          className="palette-input"
          placeholder={t("A company, a person, a job title, a screen…")}
          value={q}
          onChange={(e) => setQ(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Escape") onClose();
            if (e.key === "ArrowDown") setActive((a) => Math.min(commands.length - 1, a + 1));
            if (e.key === "ArrowUp") setActive((a) => Math.max(0, a - 1));
            if (e.key === "Enter") run(commands[active]);
          }}
          role="combobox"
          aria-expanded
          aria-controls="palette-list"
          aria-activedescendant={`pal-${active}`}
        />
        <ul id="palette-list" role="listbox">
          {commands.map((c, i) => (
            <li id={`pal-${i}`} key={`${c.hint}-${c.label}-${i}`} role="option" aria-selected={i === active} className={i === active ? "on" : ""} onMouseEnter={() => setActive(i)} onClick={() => run(c)}>
              <span className="truncate">{c.label}</span>
              <span className="muted small">{c.hint}</span>
            </li>
          ))}
          {q.trim().length >= 2 && hits.length === 0 && <li className="muted small">{t("Nothing found in your local data yet.")}</li>}
        </ul>
      </div>
    </Overlay>
  );
}

function ShortcutsHelp({ onClose }: { onClose(): void }) {
  return (
    <Modal title={t("Keyboard shortcuts")} onClose={onClose} size="lg">
      <div className="shortcuts">
        {SHORTCUTS.map((g) => (
          <section key={g.group}>
            <h3 className="section-h">{t(g.group)}</h3>
            <dl>
              {g.keys.map(([k, what]) => (
                <div key={k + what} className="shortcut-row">
                  <dt>
                    <kbd>{k}</kbd>
                  </dt>
                  <dd>{t(what)}</dd>
                </div>
              ))}
            </dl>
          </section>
        ))}
      </div>
    </Modal>
  );
}
