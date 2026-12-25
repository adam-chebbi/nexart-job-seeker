# Navigation components

| Part | Code | Notes |
|---|---|---|
| Sidebar place | `.nav` in [`Shell.tsx`](../../src/screens/Shell.tsx) | Icon + label + count; `aria-current="page"`; folds to icons (Ctrl+B, or by itself under 1100 px) |
| Place tabs | `<Tabs>` in `.place-bar` | Screens of the place; counts in sunrise only for "needs you" |
| In-page tabs | `<Tabs>` | Arrow keys, Home/End, ARIA tabs pattern |
| Command palette | `Palette` in Shell | Ctrl+K: searches the local database (companies, contacts, jobs, tenders, news) and every screen |
| Automation switch | `.automation-switch` | Pause/resume all background work |
| Status bar | `.statusbar` | Live task, its step and progress; health level (green, orange, red) linking to Health; link to Live activity |
| Drawer | `.company-drawer` | Company details over any screen; Esc closes |
