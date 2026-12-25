# Light theme

Dawn `#F3F6F7` background, white surfaces, night text. Chosen from the top bar
(sun/moon button); `brand.tsx` stores the choice and sets
`data-theme="light"` on the root.

- Sunrise as text darkens to `#b54a17` to pass AA on dawn.
- Success darkens to `#1b7063` (AA on raised surfaces).
- Primary buttons are night with dawn text.
- Print always uses light values regardless of the theme.

Values: the `:root[data-theme="light"]` block of
[`tokens.css`](../../src/design/tokens.css). A new color token must be defined
in both blocks.
