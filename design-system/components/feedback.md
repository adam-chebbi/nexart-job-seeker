# Feedback: alerts, pills, counts, toasts, progress, empty and loading

| Component | Use | Not for |
|---|---|---|
| `<Alert tone title action>` | A message inside the page: an error after an action, a limit, a missing setup | Passing confirmations (use a toast) |
| `<Pill tone>` | A state word: Free, Paid, Draft, Issued, Working, Installed, Replied | Numbers, decoration |
| `<Count n tone>` | How many things need the job seeker (sunrise) or a quiet total | Labels ("Replied" is a Pill) |
| `toast(text, tone, action?)` | Copied, saved, done, with optional Undo | Errors that need reading (those stay inline) |
| `<Progress value max label>` | Known progress: first steps, review position | Unknown waits (use a spinner or Skeleton) |
| `<Stat label value note needs>` | One figure with its label | Lists of decorative numbers |
| `<EmptyState icon title body action>` | Nothing here yet, with the first step | Errors |
| `<Skeleton rows>` | Loading a list | Short waits under 300 ms |
| `<Live text>` | Screen-reader announcement of a change | Visible text |

## Tones

`neutral` (default), `info`, `success`, `warning`, `error`, `accent`. **`accent`
means "needs you"**: a late invoice, an available skill update, a missing
a mailbox that is not connected, drafts waiting for review.

## Writing errors

Say what happened, what is safe, and what to do:

> This screen ran into a problem. Your company files are safe: every change is
> saved before it is shown. Try the screen again, or switch to another one.
> [Try again] [Report this problem]

Before this system, the same job was done by `panel-warn` (10 places),
`cost`/`free-badge`/`state-pill`/`ok-pill`/`doc-status` (5 one-off pills) and a
hand-made update popup. All now use the components above.
