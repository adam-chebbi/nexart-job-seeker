# Dialogs, drawers and overlays

| Need | Use |
|---|---|
| Confirm something hard to undo | `await confirmAction({ title, body, details, confirm, tone })` |
| A task in a window (Quick AI setup, shortcuts) | `<Modal title onClose foot size>` |
| Details next to the content (a company, with its sources) | `.drawer` |
| Jump or ask | The palette (`.overlay.overlay-top` + `.palette`) |
| Something happened in the background | `.popover-notice` (the update notice) |

All of them sit on `.overlay` (`--color-overlay`, `--z-modal`), trap focus,
close on Esc and on a click outside, return focus to where it was, and have a
labelled title. Sizes: `--dialog-sm` 460 (confirm), `md` 620, `lg` 760.

## Rules

- Do not open a dialog from a dialog. Close the first or use a step inside it.
- A confirm dialog names the action on its button ("Issue invoice", "Delete")
  and lists the exact facts (client, total, address). Cancel is always there.
- Never use `window.confirm`, `alert` or `prompt`: they ignore the theme, the
  language and the focus rules.
- Drawers do not block the page; dialogs do.
