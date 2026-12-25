import { useState } from "react";
import { Icon } from "../design/kit";
import { t } from "../i18n";

/** A list of short values: type and press Enter or comma; Backspace removes the last. */
export function TagInput({ value, onChange, placeholder, label, suggestions = [] }: { value: string[]; onChange(v: string[]): void; placeholder?: string; label: string; suggestions?: string[] }) {
  const [draft, setDraft] = useState("");
  const add = (raw: string) => {
    const parts = raw.split(/[,;\n]/).map((x) => x.trim()).filter(Boolean);
    const next = [...value];
    for (const p of parts) if (!next.some((v) => v.toLowerCase() === p.toLowerCase())) next.push(p);
    onChange(next);
    setDraft("");
  };
  const left = suggestions.filter((s) => !value.some((v) => v.toLowerCase() === s.toLowerCase())).slice(0, 8);
  return (
    <div className="tag-input">
      <ul className="chips" aria-label={label}>
        {value.map((v) => (
          <li key={v} className="chip fixed">
            {v}
            <button type="button" className="chip-x" onClick={() => onChange(value.filter((x) => x !== v))} aria-label={t("Remove {name}", { name: v })}>
              <Icon name="close" size={12} />
            </button>
          </li>
        ))}
      </ul>
      <input
        value={draft}
        placeholder={placeholder}
        aria-label={label}
        onChange={(e) => (e.target.value.includes(",") ? add(e.target.value) : setDraft(e.target.value))}
        onKeyDown={(e) => {
          if (e.key === "Enter" && draft.trim()) {
            e.preventDefault();
            add(draft);
          } else if (e.key === "Backspace" && !draft && value.length) onChange(value.slice(0, -1));
        }}
        onBlur={() => draft.trim() && add(draft)}
      />
      {left.length > 0 && (
        <div className="chips suggestions">
          {left.map((s) => (
            <button key={s} type="button" className="chip" onClick={() => add(s)}>
              + {s}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
