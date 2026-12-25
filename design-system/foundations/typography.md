# Typography

| Token | Value |
|---|---|
| `--font-ui` | Inter, system UI, Segoe UI, Noto Sans Arabic, Tahoma (Arabic-ready fallbacks) |
| `--font-title` | Fraunces, Georgia, serif (page titles and dialog titles only) |
| `--font-mono` | JetBrains Mono, Cascadia Code, Consolas (paths, model ids, JSON) |

## Scale

| Token | px | Use |
|---|---|---|
| `--text-xs` | 12 | Captions, field labels (caps), table headers, chart axes |
| `--text-sm` | 13 | Secondary text, hints, `.small` |
| `--text-md` | 14 | Body (default) |
| `--text-lg` | 16 | Palette input, notice titles |
| `--text-xl` | 20 | Dialog titles |
| `--text-2xl` | 24 | Drawer titles |
| `--text-3xl` | 30 | Page titles (`.page-title`) |
| `--text-num-lg` | 26 | Figures in `Stat` |

Before this system there were 19 different sizes in screen CSS; they are now
snapped to these 8.

## Classes ([`base.css`](../../src/design/base.css))

| Class | What |
|---|---|
| `.title` | Fraunces, tight leading |
| `.page-title` | `.title` at 3xl |
| `.section-h` | Small caps heading above a group |
| `.small` / `.caption` | sm / xs |
| `.muted` / `.secondary` | text roles |
| `.num`, `td.n`, `th.n` | Tabular numbers, end-aligned |
| `.figure` | Large number in a stat |
| `.mono`, `code`, `kbd` | Mono; `kbd` drawn as a key |
| `.truncate` | One line with ellipsis |

## Rules

- Fraunces is for titles only, never for body, buttons or numbers.
- Numbers that line up (money, tokens, counts in tables) use `.num` or `td.n`.
- Sentence case everywhere. Caps only through `.section-h` and field labels.
- Long text is allowed to wrap; truncate only single-line identifiers (model
  ids, company name) and give them a `title`.
