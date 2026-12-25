# Iconography

One set: [Lucide](https://lucide.dev) (ISC, free), wrapped by
[`src/design/icons.tsx`](../../src/design/icons.tsx). Icons are imported one by
one so the bundle carries only what is used.

```tsx
<Icon name="money" />              // decorative, hidden from screen readers
<Icon name="alert" label="Error" /> // meaningful on its own
```

| Size | px | Use |
|---|---|---|
| `ICON_SIZE.sm` | 14 | Inside small buttons, toasts |
| `ICON_SIZE.md` | 16 | Default: buttons, alerts, menu |
| `ICON_SIZE.lg` | 20 | Sidebar (18 in practice) |
| `ICON_SIZE.xl` | 28 | Empty states |

Stroke 1.75 everywhere. Names are by meaning (`approvals`, `stop`, `collapse`),
not by drawing, so a drawing can change in one place. Adding an icon: import it
in `icons.tsx`, add a meaning name to `ICONS`.

Rules: an icon-only button always has `aria-label` and a `data-tip`; icons
never replace a word for an action that is not universal (Approve stays a word).
No emoji or text symbols (◐, ■, ✕) as icons.
