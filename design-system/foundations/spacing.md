# Spacing

A 4px grid with a 2px half step: `--space-0-5 2`, `1 4`, `1-5 6`, `2 8`, `3 12`,
`4 16`, `5 20`, `6 24`, `8 32`, `10 40`, `12 48`.

| Between | Space |
|---|---|
| Icon and its label | `--space-2` (8) |
| Buttons in a row | `--space-2` |
| Fields in a form grid | `--space-3` rows, `--space-4` columns |
| Inside a card | `--space-4` × `--space-5` |
| Cards in a stack | `--space-3`–`--space-4` |
| Sections of a page | `--space-6` (`.section`) |
| Page padding | `--page-pad-y` 24 / `--page-pad-x` 32 (20/20 below 1100px) |

Off-grid values found in the old CSS (10, 14, 18, 22, 28px) were snapped to the
nearest step by the migration script. Component dimensions (a 156px rail, a
170px minimum card) stay in px: they are sizes, not spacing.
