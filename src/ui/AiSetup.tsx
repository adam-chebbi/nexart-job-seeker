import { useState } from "react";
import { api, openExternal, type AiSettings, type AiStatus, type ModelInfo } from "../backend";
import { Alert, Field, Icon, Pill, toast } from "../design/kit";
import { PROVIDERS, isFree, providerName } from "../domain/providers";
import { fmtDate, t } from "../i18n";
import { useStore } from "../store";

const COST: Record<string, string> = { "free-models": "Free models", "free-tier": "Free tier", local: "On this computer", "self-hosted": "Self-hosted", paid: "Paid" };

/**
 * Free AI providers and the fallback chain. When one model hits its limit,
 * the next one answers; the rested model comes back by itself later.
 */
export function AiSetup({ compact = false }: { compact?: boolean }) {
  const { ai, refreshAi } = useStore();
  const [open, setOpen] = useState<string | null>(null);
  const [detecting, setDetecting] = useState(false);
  if (!ai) return null;
  const save = async (patch: Partial<AiSettings>) => {
    const { keys: _k, resting: _r, tokensToday: _t, ...settings } = ai;
    void _k;
    void _r;
    void _t;
    await api.aiSave({ ...settings, ...patch });
    await refreshAi();
  };
  const detect = async () => {
    setDetecting(true);
    try {
      const found = await api.aiDetectLocal();
      if (!found.length) toast(t("No local AI found. Install Ollama or LM Studio, start it, then try again."), "info");
      else {
        const add = found.flatMap(([provider, models]) => models.slice(0, 1).map((model) => ({ provider, model }))).filter((c) => !ai.chain.some((x) => x.provider === c.provider && x.model === c.model));
        await save({ chain: [...ai.chain, ...add] });
        toast(t("Added: {list}", { list: add.map((c) => `${providerName(c.provider)} · ${c.model}`).join(", ") || "—" }), "success");
      }
    } finally {
      setDetecting(false);
    }
  };
  const list = PROVIDERS.filter((p) => !ai.freeOnly || isFree(p.cost));
  const now = Date.now();

  return (
    <div className="ai-setup">
      {!compact && (
        <div className="settings-block">
          <label className="switch">
            <input type="checkbox" checked={ai.freeOnly} onChange={(e) => void save({ freeOnly: e.target.checked })} />
            <span>{t("Free only")}</span>
          </label>
          <p className="caption">{t("When on, the core refuses any paid model, even if a key is present.")}</p>
          <label className="switch">
            <input type="checkbox" checked={ai.autoSwitch} onChange={(e) => void save({ autoSwitch: e.target.checked })} />
            <span>{t("Switch to another free model when one reaches its limit")}</span>
          </label>
          <Field label={t("Token saver")} hint={t("How much text is sent to the AI. Maximum saving sends the least and asks for short answers; repeated questions are answered from the cache for 14 days.")}>
            <select value={ai.saver} onChange={(e) => void save({ saver: e.target.value as AiSettings["saver"] })}>
              <option value="maximum">{t("Maximum saving")}</option>
              <option value="balanced">{t("Balanced")}</option>
              <option value="quality">{t("Best quality")}</option>
            </select>
          </Field>
          <Field label={t("Daily token budget (empty = no limit)")}>
            <input type="number" min={0} step={1000} value={ai.dailyBudget ?? ""} onChange={(e) => void save({ dailyBudget: e.target.value ? Number(e.target.value) : null })} />
          </Field>
          <p className="muted small">{t("Used today: {n} tokens", { n: ai.tokensToday.toLocaleString() })}</p>
        </div>
      )}

      <h3 className="section-h">{t("Order of use")}</h3>
      {ai.chain.length === 0 ? (
        <Alert tone="info">{t("No model chosen yet. Add a free key below (OpenRouter, Gemini or Groq take two minutes), or detect a local AI.")}</Alert>
      ) : (
        <ol className="chain">
          {ai.chain.map((c, i) => {
            const rest = ai.resting[`${c.provider}|${c.model}`];
            const resting = rest && rest[0] > now;
            return (
              <li key={`${c.provider}|${c.model}`}>
                <span className="chain-n">{i + 1}</span>
                <span className="min0">
                  <strong>{providerName(c.provider)}</strong> · <code className="small">{c.model}</code>
                  {resting && (
                    <div className="small warn-text">
                      {t("Resting until {time}: {why}", { time: fmtDate(rest[0], { timeStyle: "short" }), why: rest[1] })}
                    </div>
                  )}
                </span>
                <span className="row-gap">
                  <button className="btn btn-ghost btn-small btn-icon" disabled={i === 0} onClick={() => void save({ chain: move(ai.chain, i, -1) })} aria-label={t("Move up")}>
                    ↑
                  </button>
                  <button className="btn btn-ghost btn-small btn-icon" disabled={i === ai.chain.length - 1} onClick={() => void save({ chain: move(ai.chain, i, 1) })} aria-label={t("Move down")}>
                    ↓
                  </button>
                  <button
                    className="btn btn-ghost btn-small"
                    onClick={() =>
                      void api
                        .aiTest(c.provider, c.model)
                        .then((ms) => toast(t("{model} answered in {ms} ms", { model: c.model, ms }), "success"))
                        .catch((e: Error) => toast(e.message, "error"))
                    }
                  >
                    {t("Test")}
                  </button>
                  <button className="btn btn-ghost btn-small btn-icon" onClick={() => void save({ chain: ai.chain.filter((_, j) => j !== i) })} aria-label={t("Remove")}>
                    <Icon name="close" size={14} />
                  </button>
                </span>
              </li>
            );
          })}
        </ol>
      )}
      {ai.autoSwitch && ai.keys.openrouter && <p className="caption">{t("After your list, up to 5 other free OpenRouter models are tried before giving up.")}</p>}

      <div className="row-between">
        <h3 className="section-h">{t("Providers")}</h3>
        <button className={`btn btn-small ${detecting ? "is-loading" : ""}`} onClick={() => void detect()}>
          <Icon name="search" size={14} /> {t("Detect a local AI")}
        </button>
      </div>
      <ul className="providers">
        {list.map((p) => (
          <li key={p.id} className={`provider ${open === p.id ? "on" : ""}`}>
            <button className="provider-head" onClick={() => setOpen(open === p.id ? null : p.id)} aria-expanded={open === p.id}>
              <strong>{p.name}</strong>
              <Pill tone={isFree(p.cost) ? "success" : "neutral"}>{t(COST[p.cost])}</Pill>
              {(ai.keys[p.id] || p.keyless) && <Pill tone="info">{p.keyless ? t("No key needed") : t("Key saved")}</Pill>}
              <span className="muted small truncate">{t(p.free)}</span>
            </button>
            {open === p.id && <ProviderPanel status={ai} id={p.id} onChanged={refreshAi} onAdd={(model) => void save({ chain: [...ai.chain.filter((c) => !(c.provider === p.id && c.model === model)), { provider: p.id, model }] })} save={save} />}
          </li>
        ))}
      </ul>
    </div>
  );
}

function move<T>(a: T[], i: number, d: number): T[] {
  const b = [...a];
  [b[i], b[i + d]] = [b[i + d], b[i]];
  return b;
}

function ProviderPanel({ status, id, onChanged, onAdd, save }: { status: AiStatus; id: string; onChanged(): Promise<void>; onAdd(model: string): void; save(p: Partial<AiSettings>): Promise<void> }) {
  const p = PROVIDERS.find((x) => x.id === id)!;
  const [key, setKey] = useState("");
  const [models, setModels] = useState<ModelInfo[] | null>(null);
  const [model, setModel] = useState(p.suggested ?? "");
  const [url, setUrl] = useState(status.urls[id] ?? "");
  const [busy, setBusy] = useState(false);
  const load = async () => {
    setBusy(true);
    try {
      const m = await api.aiModels(id);
      setModels(status.freeOnly && p.cost === "free-models" ? m.filter((x) => x.free) : m);
      if (!model && m[0]) setModel(m[0].id);
    } catch (e) {
      toast((e as Error).message, "error");
    } finally {
      setBusy(false);
    }
  };
  return (
    <div className="provider-body">
      {p.keyUrl && (
        <button className="link small" onClick={() => void openExternal(p.keyUrl!)}>
          <Icon name="external" size={14} /> {p.keyless ? t("Download") : t("Get a free key")}
        </button>
      )}
      {p.editableUrl && (
        <Field label={t("Address")}>
          <input value={url} placeholder={id === "ollama" ? "http://localhost:11434/v1" : id === "lmstudio" ? "http://localhost:1234/v1" : "https://…/v1"} onChange={(e) => setUrl(e.target.value)} onBlur={() => void save({ urls: { ...status.urls, [id]: url } })} />
        </Field>
      )}
      {!p.keyless && (
        <div className="row-gap">
          <input type="password" value={key} placeholder={status.keys[id] ? t("Key saved. Paste a new one to replace it.") : t("Paste the key")} onChange={(e) => setKey(e.target.value)} autoComplete="off" aria-label={t("Key")} />
          <button
            className="btn"
            disabled={!key.trim()}
            onClick={() =>
              void api
                .aiSetKey(id, key.trim())
                .then(onChanged)
                .then(() => (setKey(""), toast(t("Key saved in the system vault"), "success"), load()))
                .catch((e: Error) => toast(e.message, "error"))
            }
          >
            {t("Save")}
          </button>
          {status.keys[id] && (
            <button className="btn btn-ghost" onClick={() => void api.aiForgetKey(id).then(onChanged)}>
              {t("Forget")}
            </button>
          )}
        </div>
      )}
      <div className="row-gap">
        {models ? (
          <select value={model} onChange={(e) => setModel(e.target.value)} aria-label={t("Model")}>
            {models.map((m) => (
              <option key={m.id} value={m.id}>
                {m.name || m.id}
                {m.free ? ` · ${t("free")}` : ""}
              </option>
            ))}
          </select>
        ) : (
          <input value={model} onChange={(e) => setModel(e.target.value)} placeholder={t("Model name")} aria-label={t("Model")} />
        )}
        <button className={`btn btn-small ${busy ? "is-loading" : ""}`} onClick={() => void load()} disabled={!p.keyless && !status.keys[id]}>
          {t("List models")}
        </button>
        <button className="btn btn-small btn-primary" disabled={!model.trim()} onClick={() => onAdd(model.trim())}>
          {t("Add to the order")}
        </button>
      </div>
    </div>
  );
}
