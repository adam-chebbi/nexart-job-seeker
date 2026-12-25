# Borders and radius

| Token | Value | Use |
|---|---|---|
| `--border-width` | 1px | Every card, control, divider |
| `--border-width-strong` | 2px | Focus outline |
| `--border-width-accent` | 3px | The start edge of alerts, toasts, the update notice, the active rail item |
| `--radius-xs` | 2 | Progress bars, small marks |
| `--radius-sm` | 4 | Keys, code chips |
| `--radius-md` | 6 | Buttons, inputs, menus items, cards inside cards |
| `--radius-lg` | 10 | Cards, dialogs, menus |
| `--radius-full` | 999 | Pills, counts, dots |

Seven different radii existed before; there are now five. Accent edges use
`border-inline-start` so they flip for right-to-left languages.
