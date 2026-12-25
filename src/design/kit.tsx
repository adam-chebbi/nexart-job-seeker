// The Nexart HQ design system, React layer: the parts every screen is built from.
// Styles: src/design/*.css. Rules and examples: design-system/components/*.md.

import { useEffect, useRef, useState, type CSSProperties, type KeyboardEvent, type MouseEvent as ReactMouseEvent, type ReactNode, type RefObject } from "react";
import { createPortal } from "react-dom";
import { create } from "zustand";
import { t } from "../i18n";
import { Icon, type IconName } from "./icons";

export { Icon, ICON_SIZE } from "./icons";
export type { IconName } from "./icons";

// ---------- page ----------

export function PageHead({ title, lead, actions }: { title: string; lead?: ReactNode; actions?: ReactNode }) {
  return (
    <header className="page-head">
      <div>
        <h1 className="title page-title">{title}</h1>
        {lead && <p className="muted">{lead}</p>}
      </div>
      {actions && <div className="page-actions">{actions}</div>}
    </header>
  );
}

// ---------- tabs ----------

export interface TabItem<T extends string> {
  id: T;
  label: string;
  count?: number;
  /** Count tone: "needs" uses sunrise (PRD 9.4: only for what needs the owner). */
  tone?: "needs" | "quiet";
}

/** Tabs with arrow keys, Home and End, as the ARIA pattern asks. */
export function Tabs<T extends string>({ items, value, onChange, label, className = "" }: { items: TabItem<T>[]; value: T; onChange(id: T): void; label: string; className?: string }) {
  const onKey = (e: KeyboardEvent<HTMLDivElement>) => {
    const i = items.findIndex((x) => x.id === value);
    let next = -1;
    if (e.key === "ArrowRight") next = (i + 1) % items.length;
    if (e.key === "ArrowLeft") next = (i - 1 + items.length) % items.length;
    if (e.key === "Home") next = 0;
    if (e.key === "End") next = items.length - 1;
    if (next < 0) return;
    e.preventDefault();
    onChange(items[next].id);
    (e.currentTarget.querySelectorAll<HTMLButtonElement>("[role=tab]")[next])?.focus();
  };
  return (
    <div className={`kit-tabs ${className}`} role="tablist" aria-label={label} onKeyDown={onKey}>
      {items.map((x) => (
        <button key={x.id} role="tab" aria-selected={x.id === value} tabIndex={x.id === value ? 0 : -1} className={`kit-tab ${x.id === value ? "on" : ""}`} onClick={() => onChange(x.id)}>
          {x.label}
          {!!x.count && <Count n={x.count} tone={x.tone ?? "quiet"} />}
        </button>
      ))}
    </div>
  );
}

export function Count({ n, tone = "needs", label }: { n: number; tone?: "needs" | "quiet"; label?: string }) {
  if (!n) return null;
  return (
    <span className={`badge ${tone === "quiet" ? "badge-quiet" : ""}`} aria-label={label}>
      {n > 99 ? "99+" : n}
    </span>
  );
}

// ---------- forms ----------

export function FormGrid({ children }: { children: ReactNode }) {
  return <div className="form-grid">{children}</div>;
}

export function Field({ label, hint, error, wide, children }: { label: string; hint?: string; error?: string | null; wide?: boolean; children: ReactNode }) {
  return (
    <label className={`field ${wide ? "span2" : ""}`}>
      <span className="field-label">{label}</span>
      {children}
      {hint && !error && <span className="field-hint">{hint}</span>}
      {error && (
        <span className="field-error" role="alert">
          {error}
        </span>
      )}
    </label>
  );
}

// ---------- states ----------

export function EmptyState({ icon, title, body, action }: { icon?: ReactNode; title: string; body?: ReactNode; action?: ReactNode }) {
  return (
    <div className="empty-state">
      {icon && <div className="empty-icon" aria-hidden>{icon}</div>}
      <strong>{title}</strong>
      {body && <p className="muted small">{body}</p>}
      {action}
    </div>
  );
}

export function Skeleton({ rows = 3 }: { rows?: number }) {
  return (
    <div className="skeleton" aria-busy="true" aria-label={t("Loading…")}>
      {Array.from({ length: rows }, (_, i) => (
        <span key={i} style={{ width: `${92 - ((i * 17) % 35)}%` }} />
      ))}
    </div>
  );
}

/** Polite announcements for screen readers ("Sending…", "Saved"). */
export function Live({ text }: { text: string | null }) {
  return (
    <span className="sr-only" aria-live="polite">
      {text ?? ""}
    </span>
  );
}

// ---------- dialogs ----------

const FOCUSABLE = 'a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

/** Keeps Tab inside a dialog and gives focus back when it closes. */
export function useFocusTrap(ref: RefObject<HTMLElement | null>, active = true) {
  useEffect(() => {
    if (!active) return;
    const before = document.activeElement as HTMLElement | null;
    const box = ref.current;
    if (box && !box.contains(document.activeElement)) box.querySelector<HTMLElement>("[autofocus], " + FOCUSABLE)?.focus();
    const onKey = (e: globalThis.KeyboardEvent) => {
      if (e.key !== "Tab" || !ref.current) return;
      const list = [...ref.current.querySelectorAll<HTMLElement>(FOCUSABLE)].filter((el) => el.offsetParent !== null);
      if (!list.length) return;
      const first = list[0];
      const last = list[list.length - 1];
      if (e.shiftKey && document.activeElement === first) {
        e.preventDefault();
        last.focus();
      } else if (!e.shiftKey && document.activeElement === last) {
        e.preventDefault();
        first.focus();
      }
    };
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("keydown", onKey);
      before?.focus?.();
    };
  }, [ref, active]);
}

export interface ConfirmRequest {
  title: string;
  /** What will happen, in plain words. */
  body?: string;
  /** The exact facts, one per line (to, amount, number…). */
  details?: string[];
  confirm: string;
  cancel?: string;
  tone?: "primary" | "danger";
}

interface ConfirmState {
  open: (ConfirmRequest & { resolve(ok: boolean): void }) | null;
}

const useConfirmStore = create<ConfirmState>(() => ({ open: null }));

/**
 * Our own confirm dialog, for every moment that is hard to undo: it shows
 * exactly what will happen, follows the theme and the language.
 */
export function confirmAction(req: ConfirmRequest): Promise<boolean> {
  return new Promise((resolve) => {
    useConfirmStore.getState().open?.resolve(false);
    useConfirmStore.setState({ open: { ...req, resolve } });
  });
}

export function ConfirmHost() {
  const open = useConfirmStore((s) => s.open);
  const box = useRef<HTMLDivElement>(null);
  useFocusTrap(box, !!open);
  if (!open) return null;
  const done = (ok: boolean) => {
    useConfirmStore.setState({ open: null });
    open.resolve(ok);
  };
  return (
    <Overlay onDismiss={() => done(false)}>
      <div
        ref={box}
        className="modal modal-sm confirm"
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="confirm-title"
        aria-describedby="confirm-body"
        onMouseDown={(e) => e.stopPropagation()}
        onKeyDown={(e) => {
          if (e.key === "Escape") done(false);
        }}
      >
        <h2 id="confirm-title" className="title">
          {open.title}
        </h2>
        <div id="confirm-body">
          {open.body && <p>{open.body}</p>}
          {open.details?.length ? (
            <ul className="confirm-details">
              {open.details.map((d) => (
                <li key={d}>{d}</li>
              ))}
            </ul>
          ) : null}
        </div>
        <div className="confirm-actions">
          <button className="btn btn-ghost" onClick={() => done(false)}>
            {open.cancel ?? t("Cancel")}
          </button>
          <button className={`btn ${open.tone === "danger" ? "btn-danger" : "btn-primary"}`} autoFocus onClick={() => done(true)}>
            {open.confirm}
          </button>
        </div>
      </div>
    </Overlay>
  );
}

// ---------- status ----------

export type Tone = "neutral" | "info" | "success" | "warning" | "error" | "accent";

/** A short status word: Free, Paid, Waiting, Done. Not a count (use Count). */
export function Pill({ tone = "neutral", children, title }: { tone?: Tone; children: ReactNode; title?: string }) {
  return (
    <span className={`pill ${tone === "neutral" ? "" : `pill-${tone}`}`} title={title}>
      {children}
    </span>
  );
}

const ALERT_ICON: Record<Exclude<Tone, "neutral">, IconName> = { info: "info", success: "success", warning: "warning", error: "alert", accent: "alert" };

/**
 * A message inside the page. Errors say what happened, what is safe and what
 * to do (PRD 9.3), so `children` is the explanation and `action` the next step.
 */
export function Alert({ tone = "info", title, children, action, live = tone === "error" }: { tone?: Exclude<Tone, "neutral">; title?: string; children?: ReactNode; action?: ReactNode; live?: boolean }) {
  return (
    <div className={`alert alert-${tone}`} role={live ? "alert" : undefined}>
      <Icon name={ALERT_ICON[tone]} />
      <div className="alert-body">
        {title && <strong>{title}</strong>}
        {children && <div>{children}</div>}
        {action && <div className="alert-actions">{action}</div>}
      </div>
    </div>
  );
}

export function Progress({ value, max = 100, tone = "accent", label }: { value: number; max?: number; tone?: "accent" | "success" | "neutral"; label: string }) {
  const pct = max > 0 ? Math.max(0, Math.min(100, (value / max) * 100)) : 0;
  return (
    <div className={`progress ${tone === "neutral" ? "" : `progress-${tone}`}`} role="progressbar" aria-label={label} aria-valuemin={0} aria-valuemax={max} aria-valuenow={value}>
      <span style={{ width: `${pct}%` }} />
    </div>
  );
}

/** One figure with its label: a total, a count, a date. `needs` marks what needs the owner. */
export function Stat({ label, value, note, needs }: { label: string; value: ReactNode; note?: ReactNode; needs?: boolean }) {
  return (
    <div className={`stat ${needs ? "needs" : ""}`}>
      <span className="stat-label">{label}</span>
      <span className="figure">{value}</span>
      {note && <span className="stat-note">{note}</span>}
    </div>
  );
}

// ---------- dialogs ----------

/**
 * The one dialog. Esc and the backdrop close it, Tab stays inside, focus goes
 * back where it was. `foot` holds the buttons, main action last.
 */
/**
 * Every dialog renders at the top of the document, never inside a page.
 * Pages are size containers (container queries), and a container traps
 * position: fixed, so a dialog opened from a page would be squeezed into
 * that page instead of covering the window.
 */
export function Overlay({ children, className = "", onDismiss }: { children: ReactNode; className?: string; onDismiss(): void }) {
  return createPortal(
    <div className={`overlay ${className}`} onMouseDown={onDismiss}>
      {children}
    </div>,
    document.body,
  );
}

export function Modal({ title, onClose, children, foot, size = "md", className = "", role = "dialog" }: { title: ReactNode; onClose(): void; children: ReactNode; foot?: ReactNode; size?: "sm" | "md" | "lg"; className?: string; role?: "dialog" | "alertdialog" }) {
  const box = useRef<HTMLDivElement>(null);
  const id = useRef(`modal-${Math.random().toString(36).slice(2, 8)}`).current;
  useFocusTrap(box);
  return (
    <Overlay onDismiss={onClose}>
      <div
        ref={box}
        className={`modal ${size === "md" ? "" : `modal-${size}`} ${className}`}
        role={role}
        aria-modal="true"
        aria-labelledby={id}
        onMouseDown={(e) => e.stopPropagation()}
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            e.stopPropagation();
            onClose();
          }
        }}
      >
        <div className="modal-head">
          <h2 id={id} className="title">
            {title}
          </h2>
          <button className="btn btn-ghost btn-small btn-icon" onClick={onClose} aria-label={t("Close")}>
            <Icon name="close" />
          </button>
        </div>
        {children}
        {foot && <div className="modal-foot">{foot}</div>}
      </div>
    </Overlay>
  );
}

// ---------- menus ----------

export interface MenuItem {
  label: string;
  run(): void;
  hint?: string;
  shortcut?: string;
  danger?: boolean;
  disabled?: boolean;
  /** Draw a line above this item. */
  separated?: boolean;
}

/** A list of actions. Arrow keys move, Enter runs, Esc closes. */
export function Menu({ items, onClose, label, style, className = "" }: { items: MenuItem[]; onClose(): void; label: string; style?: CSSProperties; className?: string }) {
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    box.current?.querySelector<HTMLElement>("[role=menuitem]:not([disabled])")?.focus();
    const away = (e: globalThis.MouseEvent) => {
      if (box.current && !box.current.contains(e.target as Node)) onClose();
    };
    const blur = () => onClose();
    document.addEventListener("mousedown", away);
    window.addEventListener("blur", blur);
    window.addEventListener("resize", blur);
    return () => {
      document.removeEventListener("mousedown", away);
      window.removeEventListener("blur", blur);
      window.removeEventListener("resize", blur);
    };
  }, [onClose]);
  const onKey = (e: KeyboardEvent<HTMLDivElement>) => {
    const list = [...(box.current?.querySelectorAll<HTMLElement>("[role=menuitem]:not([disabled])") ?? [])];
    const i = list.indexOf(document.activeElement as HTMLElement);
    if (e.key === "Escape" || e.key === "Tab") {
      e.preventDefault();
      onClose();
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      list[(i + 1) % list.length]?.focus();
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      list[(i - 1 + list.length) % list.length]?.focus();
    } else if (e.key === "Home") list[0]?.focus();
    else if (e.key === "End") list[list.length - 1]?.focus();
  };
  return (
    <div ref={box} className={`menu ${className}`} role="menu" aria-label={label} style={style} onKeyDown={onKey}>
      {items.map((it) => (
        <div key={it.label} className="menu-group">
          {it.separated && <div className="menu-sep" role="separator" />}
          <button
            role="menuitem"
            className={it.danger ? "danger" : ""}
            disabled={it.disabled}
            onClick={() => {
              onClose();
              it.run();
            }}
          >
            <span className="menu-item-text">
              {it.label}
              {it.hint && <span className="caption">{it.hint}</span>}
            </span>
            {it.shortcut && <kbd className="menu-shortcut">{it.shortcut}</kbd>}
          </button>
        </div>
      ))}
    </div>
  );
}

/**
 * Right-click menu for a row or card. It only repeats actions that are also
 * visible on screen (PRD 9.3: nothing hidden behind right-click). The
 * keyboard opens it with Shift+F10 or the context-menu key.
 */
export function useContextMenu(items: () => MenuItem[], label: string) {
  const [at, setAt] = useState<{ x: number; y: number } | null>(null);
  const open = (x: number, y: number) => {
    const w = 240;
    const h = 40 * items().length + 16;
    setAt({ x: Math.min(x, window.innerWidth - w - 8), y: Math.min(y, window.innerHeight - h - 8) });
  };
  const bind = {
    onContextMenu: (e: ReactMouseEvent) => {
      e.preventDefault();
      open(e.clientX, e.clientY);
    },
    onKeyDown: (e: KeyboardEvent) => {
      if (e.key === "ContextMenu" || (e.shiftKey && e.key === "F10")) {
        e.preventDefault();
        const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
        open(r.left + 16, r.top + 16);
      }
    },
  };
  // Portalled for the same reason as dialogs: window coordinates must mean the window.
  const menu = at ? createPortal(<Menu items={items()} label={label} onClose={() => setAt(null)} className="menu-fixed" style={{ left: at.x, top: at.y }} />, document.body) : null;
  return { bind, menu };
}

// ---------- toasts ----------

export interface ToastItem {
  id: number;
  text: string;
  tone: "info" | "success" | "error";
  action?: { label: string; run(): void };
}

const useToasts = create<{ list: ToastItem[] }>(() => ({ list: [] }));
let toastId = 0;

/**
 * A short note at the bottom end corner: "Copied", "Saved", "Undo". Errors
 * stay until dismissed; the others leave after a few seconds.
 */
export function toast(text: string, tone: ToastItem["tone"] = "info", action?: ToastItem["action"]) {
  const id = ++toastId;
  useToasts.setState((s) => ({ list: [...s.list.slice(-2), { id, text, tone, action }] }));
  if (tone !== "error") setTimeout(() => dismissToast(id), action ? 8000 : 4000);
  return id;
}

export function dismissToast(id: number) {
  useToasts.setState((s) => ({ list: s.list.filter((x) => x.id !== id) }));
}

export function ToastHost({ extra }: { extra?: ReactNode }) {
  const list = useToasts((s) => s.list);
  if (!list.length && !extra) return null;
  return (
    <div className="toast-stack" aria-live="polite">
      {extra}
      {list.map((x) => (
        <div key={x.id} className={`toast toast-${x.tone}`} role={x.tone === "error" ? "alert" : "status"}>
          <span>{x.text}</span>
          {x.action && (
            <button
              className="btn btn-small"
              onClick={() => {
                dismissToast(x.id);
                x.action!.run();
              }}
            >
              {x.action.label}
            </button>
          )}
          <button className="btn btn-ghost btn-small btn-icon" onClick={() => dismissToast(x.id)} aria-label={t("Dismiss")}>
            <Icon name="close" size={14} />
          </button>
        </div>
      ))}
    </div>
  );
}

// ---------- desktop helpers ----------

/** Copy text and say so. Works in the desktop app and the browser. */
export async function copyText(text: string, done = t("Copied")) {
  try {
    await navigator.clipboard.writeText(text);
    toast(done, "success");
  } catch {
    toast(t("Could not copy. Select the text and press Ctrl+C."), "error");
  }
}
