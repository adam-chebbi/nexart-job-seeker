# Colors

Source: [`src/design/tokens.css`](../../src/design/tokens.css). Brand values shared with Nexart HQ:
night `#0F1724`, dawn `#F3F6F7`, sunrise `#EC6B2D`.

## Roles

| Token | Dark | Light | Use |
|---|---|---|---|
| `--color-bg` | `#0f1724` night | `#f3f6f7` dawn | Window and page background |
| `--color-surface` | `#151f2e` | `#ffffff` | Cards, panels, dialogs, menus |
| `--color-surface-raised` | `#1c2839` | `#e9eef1` | Inside a card: code, draft text, selected nav |
| `--color-surface-sunken` | `#0b121c` | `#f8fafb` | Inputs |
| `--color-border` / `-strong` | `#273447` / `#3b4c63` | `#d5dce2` / `#aab6c1` | Card edges / control edges, hover |
| `--color-divider` | `#1f2b3c` | `#e4e9ed` | Rows in lists and tables |
| `--color-text` | dawn | night | Body text, headings |
| `--color-text-secondary` | `#c3ccd6` | `#334155` | Supporting text, values in charts |
| `--color-text-muted` | `#94a2b4` | `#566577` | Labels, captions, hints |
| `--color-text-disabled` | `#5d6b7d` | `#9aa6b2` | Disabled controls only (exempt from AA) |
| `--color-primary` | dawn | night | The one main button per screen |
| `--color-accent` | sunrise | sunrise | **Only** what needs the person: drafts to review, the "needs you" counts, applied pins on the map |
| `--color-accent-text` | `#f0814d` | `#b54a17` | Sunrise as text (AA on every surface) |
| `--color-accent-soft` | 14% sunrise | 14% sunrise | Background of accent alerts and icons |
| `--color-success` | `#3fa796` | `#1b7063` | Done, free, connected, paid |
| `--color-warning` | `#e0a43a` | `#8a5a00` | Something to check, not broken |
| `--color-error` | `#f07171` | `#b42828` | Failed, blocked, destructive (text) |
| `--color-error-fill` | `#c53030` | `#b42828` | Danger button fill, with white text |
| `--color-info` / `--color-focus` | `#8fb4ff` | `#2b5fd9` | Neutral information, "working", focus ring |
| `--color-hover` / `-active` / `-selected` | translucent | translucent | Interaction states over any surface |

Each status color has a `-soft` partner for alert backgrounds.

## Rules

- **Sunrise means "needs you".** Never for decoration, branding accents, links,
  charts or success. If a screen has nothing waiting, it has no orange.
- **Status is never color alone.** Every status color comes with an icon
  (`Alert`) or a word (`Pill`).
- **Text wears text tokens.** Chart values, legends and labels use
  `--color-text*`, not series colors.
- **No raw colors in screen CSS.** The one exception is `color-mix()` over a
  token (onboarding dawn glow, translucent focus).

## Contrast (tested)

[`contrast.test.ts`](../../src/design/contrast.test.ts) checks, in both themes:
every text role above (text, secondary, muted, accent-text, success, warning,
error, info) on bg, surface, raised and sunken at **4.5:1**; button text on
primary and primary-hover; numbers on the accent; focus ring at **3:1**.
The light success green was darkened from `#1f7a6c` to `#1b7063` when the test
caught 4.43:1 on raised surfaces.
