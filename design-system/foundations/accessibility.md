# Accessibility

Target: WCAG 2.2 AA, keyboard-complete, screen-reader usable, French and
English today, ready for Arabic (RTL).

## Built in

| Need | How |
|---|---|
| Contrast | Tokens tested by `contrast.test.ts` (text 4.5:1, focus 3:1) |
| Focus | `:focus-visible` ring `--color-focus`, 2px, offset 2px, on every control |
| Skip link | "Skip to content" is the first Tab stop, jumps to `#main` |
| Keyboard | Ctrl+K palette, Alt+1–4 places, Ctrl+B sidebar, ?/F1 shortcuts, arrows in Tabs and Menu, Shift+F10 / Menu key for row actions |
| Dialogs | `Modal` and `ConfirmHost` trap focus, close on Esc, return focus to where it was, have `aria-modal` and a labelled title |
| Live updates | Status bar is `aria-live="polite"`; `Live` announces "Sending…", "Saved"; error toasts use `role="alert"` |
| Names | Icon-only buttons have `aria-label`; the folded sidebar gives each item its label and a tooltip |
| Charts | `role="img"` with every value in the label, plus a "Show table" view |
| Motion | `prefers-reduced-motion` sets every duration to ~0 |
| Forced colors | Chart bars switch to `CanvasText` |
| RTL | Logical properties (`inset-inline-start`, `padding-inline-*`, `border-inline-start`, `text-align: start`) everywhere |

## Rules for new work

- Every input has a visible label (`Field` or `<label>`). Placeholder is not a label.
- Errors say what happened, what is safe, what to do, and are announced.
- Nothing appears only on hover or right-click.
- Targets are at least 28px high (`--control-sm`).
- Run the [quality checklist](../implementation/quality-checklist.md) with the keyboard only.
