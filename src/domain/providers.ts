// Mirrors PROVIDERS in src-tauri/src/ai.rs. The core enforces "free only";
// this list only drives the interface.
import type { Cost } from "../backend";

export interface ProviderInfo {
  id: string;
  name: string;
  cost: Cost;
  keyless: boolean;
  editableUrl: boolean;
  /** Where to get a free key. */
  keyUrl?: string;
  /** One line on what the free offer is, in English (translated by t()). */
  free: string;
  suggested?: string;
}

export const PROVIDERS: ProviderInfo[] = [
  { id: "openrouter", name: "OpenRouter", cost: "free-models", keyless: false, editableUrl: false, keyUrl: "https://openrouter.ai/keys", free: "Dozens of free models behind one key. The app picks only models marked free.", suggested: "openrouter/free" },
  { id: "gemini", name: "Google Gemini", cost: "free-tier", keyless: false, editableUrl: false, keyUrl: "https://aistudio.google.com/apikey", free: "Free daily quota with a Google account.", suggested: "gemini-2.5-flash" },
  { id: "groq", name: "Groq", cost: "free-tier", keyless: false, editableUrl: false, keyUrl: "https://console.groq.com/keys", free: "Free tier with per-minute limits, very fast.", suggested: "llama-3.3-70b-versatile" },
  { id: "cerebras", name: "Cerebras", cost: "free-tier", keyless: false, editableUrl: false, keyUrl: "https://cloud.cerebras.ai", free: "Free tier with a daily token allowance.", suggested: "llama-3.3-70b" },
  { id: "mistral", name: "Mistral", cost: "free-tier", keyless: false, editableUrl: false, keyUrl: "https://console.mistral.ai/api-keys", free: "Free experiment plan; strong in French.", suggested: "mistral-small-latest" },
  { id: "github", name: "GitHub Models", cost: "free-tier", keyless: false, editableUrl: false, keyUrl: "https://github.com/settings/tokens", free: "Free with a GitHub account (token with models access).", suggested: "openai/gpt-4.1-mini" },
  { id: "huggingface", name: "Hugging Face", cost: "free-tier", keyless: false, editableUrl: false, keyUrl: "https://huggingface.co/settings/tokens", free: "Small free monthly credit across many open models." },
  { id: "nvidia", name: "NVIDIA NIM", cost: "free-tier", keyless: false, editableUrl: false, keyUrl: "https://build.nvidia.com", free: "Free developer credits on hosted open models." },
  { id: "ollama", name: "Ollama", cost: "local", keyless: true, editableUrl: true, keyUrl: "https://ollama.com/download", free: "Runs on this computer. Free, private, no limits; needs a recent PC." },
  { id: "lmstudio", name: "LM Studio", cost: "local", keyless: true, editableUrl: true, keyUrl: "https://lmstudio.ai", free: "Runs on this computer. Free and private." },
  { id: "omniroute", name: "OmniRoute", cost: "self-hosted", keyless: false, editableUrl: true, free: "Your own router in front of several providers." },
  { id: "anthropic", name: "Anthropic", cost: "paid", keyless: false, editableUrl: false, free: "Paid. Used only if you turn off “Free only”." },
  { id: "openai", name: "OpenAI", cost: "paid", keyless: false, editableUrl: false, free: "Paid. Used only if you turn off “Free only”." },
  { id: "deepseek", name: "DeepSeek", cost: "paid", keyless: false, editableUrl: false, free: "Paid, low cost. Used only if you turn off “Free only”." },
  { id: "custom", name: "Custom", cost: "paid", keyless: true, editableUrl: true, free: "Any OpenAI-compatible address." },
];

export const providerName = (id: string) => PROVIDERS.find((p) => p.id === id)?.name ?? id;
export const isFree = (c: Cost) => c === "free-models" || c === "free-tier" || c === "local" || c === "self-hosted";
