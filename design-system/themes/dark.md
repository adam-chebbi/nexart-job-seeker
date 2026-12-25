# Dark theme (default)

Night `#0F1724` background, `#151f2e` surfaces, dawn text. Built for long
sessions and evening search sessions. The window background in
`tauri.conf.json` is the same night, so the app opens without a flash.

- Surfaces step up in lightness (bg → surface → raised); inputs step down
  (sunken).
- Hover and selection are translucent so they work on every surface.
- The dark wordmark file carries its own night background, matched to `--color-bg`.
- Chart colors are separate steps validated on the dark surface, not an
  automatic inversion.

Values: the `:root` block of [`tokens.css`](../../src/design/tokens.css).
