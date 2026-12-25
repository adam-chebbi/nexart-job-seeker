import { useCallback, useEffect, useRef, useState } from "react";
import { api, on, type UpdateInfo } from "../backend";
import { t } from "../i18n";
import { running, useStore } from "../store";

// Automatic updates. The core checks 20 s after start and every 6 hours and
// sends "update-available". With automatic updates on (the default) and no
// task running, the update installs after a 15 s countdown you can cancel;
// otherwise this asks first. The core verifies the signature either way.

const COUNTDOWN_S = 15;

type View = { kind: "ask" | "countdown"; info: UpdateInfo; left: number } | { kind: "installing"; info: UpdateInfo } | { kind: "error"; info: UpdateInfo; error: string };

export function UpdatePopup() {
  const [view, setView] = useState<View | null>(null);
  const skipped = useRef<string | null>(null);
  const { tasks } = useStore();
  const busy = running(tasks).length > 0;
  const busyRef = useRef(busy);
  busyRef.current = busy;

  const install = useCallback((info: UpdateInfo) => {
    setView({ kind: "installing", info });
    api.updateInstall().catch((e: unknown) => setView({ kind: "error", info, error: t(e instanceof Error ? e.message : String(e)) }));
  }, []);

  useEffect(() => {
    let off: (() => void) | undefined;
    void on<UpdateInfo>("update-available", (info) => {
      if (info.version === skipped.current) return;
      void api.updateAutoGet().then((auto) => {
        const kind = (auto ?? true) && !busyRef.current ? "countdown" : "ask";
        setView((v) => v ?? { kind, info, left: COUNTDOWN_S });
      });
    }).then((u) => (off = u));
    return () => off?.();
  }, []);

  useEffect(() => {
    if (view?.kind !== "countdown") return;
    if (busy) {
      setView({ ...view, kind: "ask" });
      return;
    }
    if (view.left <= 0) {
      install(view.info);
      return;
    }
    const id = window.setTimeout(() => setView({ ...view, left: view.left - 1 }), 1000);
    return () => window.clearTimeout(id);
  }, [view, install, busy]);

  if (!view) return null;
  const later = () => {
    skipped.current = view.info.version;
    setView(null);
  };
  const { info } = view;

  return (
    <div className="popover-notice" role="alertdialog" aria-live="polite" aria-labelledby="update-title">
      <h2 id="update-title" className="title">{t("New version: {v}", { v: info.version })}</h2>
      <p className="muted small">{t("You have {c}. The update is signed and checked before it is installed. Your companies, messages and CV are not touched.", { c: info.current })}</p>
      {info.notes && <p className="small update-notes">{info.notes.slice(0, 400)}</p>}
      {view.kind === "countdown" && <p className="small">{t("Installing in {n} s. The app restarts by itself.", { n: view.left })}</p>}
      {view.kind === "ask" && busy && <p className="small">{t("A task is running: install when it has finished, or now.")}</p>}
      {view.kind === "installing" && <p className="small">{t("Downloading and checking the signature…")}</p>}
      {view.kind === "error" && (
        <p className="small error" role="alert">
          {view.error}
        </p>
      )}
      <div className="modal-foot">
        {view.kind !== "installing" && (
          <>
            <button className="btn btn-small" onClick={later}>
              {view.kind === "countdown" ? t("Not now") : t("Later")}
            </button>
            <button className="btn btn-primary btn-small" onClick={() => install(info)}>
              {view.kind === "error" ? t("Try again") : t("Install and restart")}
            </button>
          </>
        )}
      </div>
    </div>
  );
}

/** Settings → App: version, automatic updates, check now. */
export function UpdateSettings({ version }: { version: string }) {
  const [auto, setAuto] = useState(true);
  const [state, setState] = useState<{ kind: "idle" | "checking" | "none" | "installing" } | { kind: "found"; info: UpdateInfo } | { kind: "error"; error: string }>({ kind: "idle" });
  useEffect(() => {
    void api.updateAutoGet().then((a) => setAuto(a ?? true), () => {});
  }, []);
  const toggle = (v: boolean) => {
    setAuto(v);
    void api.updateAutoSet(v).catch(() => {});
  };
  const check = () => {
    setState({ kind: "checking" });
    api.updateCheck().then(
      (info) => setState(info ? { kind: "found", info } : { kind: "none" }),
      (e: unknown) => setState({ kind: "error", error: t(e instanceof Error ? e.message : String(e)) }),
    );
  };
  const install = () => {
    setState({ kind: "installing" });
    api.updateInstall().catch((e: unknown) => setState({ kind: "error", error: t(e instanceof Error ? e.message : String(e)) }));
  };
  return (
    <div className="settings-block">
      <h2 className="section-h">{t("Updates")}</h2>
      <label className="switch">
        <input type="checkbox" checked={auto} onChange={(e) => toggle(e.target.checked)} />
        <span>{t("Install updates automatically")}</span>
      </label>
      <p className="caption">{t("New versions come from the project's GitHub releases, signed. With this on, an update installs after a 15 s countdown you can cancel, never while a task is running.")}</p>
      <div className="row">
        <button className={`btn ${state.kind === "checking" ? "is-loading" : ""}`} onClick={check} disabled={state.kind === "checking" || state.kind === "installing"}>
          {t("Check for updates")}
        </button>
        {state.kind === "found" && (
          <button className="btn btn-primary" onClick={install}>
            {t("Install {v} and restart", { v: state.info.version })}
          </button>
        )}
      </div>
      <p className="caption" role="status">
        {state.kind === "none" && t("Version {v} is the newest.", { v: version })}
        {state.kind === "found" && t("Version {v} is available.", { v: state.info.version })}
        {state.kind === "installing" && t("Downloading and checking the signature…")}
        {state.kind === "error" && state.error}
      </p>
    </div>
  );
}
