# Window management

Defined in [`src-tauri/tauri.conf.json`](../../src-tauri/tauri.conf.json):
1320 × 840 by default, minimum **980 × 640**, centered.

- Shell grid: top bar 52 px, sidebar 192 px (56 px folded), status bar 40 px.
- Under 1100 px the sidebar folds by itself; under 1180 px two-pane screens
  (Live activity, Scraper builder) stack; under 980 px the review queue stacks.
- Large monitors (≥1680 px) widen wide pages and dialogs; reading width stays.
- Closing the window hides it to the tray when "keep working" is on.
