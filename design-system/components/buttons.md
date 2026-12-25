# Buttons

CSS: `.btn` in [`components.css`](../../src/design/components.css).

| Variant | Class | Use |
|---|---|---|
| Default | `btn` | Secondary actions: Edit, Paste, Add them |
| Primary | `btn btn-primary` | **The one main action of the screen or dialog** (Approve, New invoice, Connect and test) |
| Ghost | `btn btn-ghost` | Quiet actions: Reject, Cancel, Hide, tool buttons in the top bar |
| Danger | `btn btn-danger` | Confirming a destructive action (in `confirmAction`, Stop AI while working) |
| Small / large | `btn-small` / `btn-large` | 28px in rows, cards and toolbars / 40px for a single call to action |
| Icon only | `btn btn-icon` + `aria-label` + `data-tip` | Close, theme, fold sidebar |
| Toggle | `aria-pressed` | Simple view, Show table |
| Busy | `is-loading` | Keeps its width, shows a spinner, blocks clicks |
| Link | `link` | An action inside a sentence ("Connect one") |

## Rules

- One `btn-primary` per screen and per dialog. In a list, each row may have its
  own primary only when that row *is* the task (Approve on an approval card).
- Label with a verb and the object when it is not obvious: "Issue invoice",
  "Open the folder", not "OK" or "Submit".
- Order: main action last in dialogs (`modal-foot`), first in cards and rows.
- Disabled buttons say why nearby (a hint or the field error), never silently.
- Danger is red only at the moment of confirmation; the entry button (Delete)
  stays ghost.
