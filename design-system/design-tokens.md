# Design tokens

All tokens live in [`src/design/tokens.css`](../src/design/tokens.css) as CSS
custom properties on `:root` (dark, the default) and `:root[data-theme="light"]`.
Screen CSS uses only these. Details per family are in [foundations/](foundations/).

## Families

| Family | Prefix | Examples |
|---|---|---|
| Font families | `--font-` | `--font-ui` (Inter), `--font-title` (Fraunces), `--font-mono` |
| Font sizes | `--text-` | `xs 12` · `sm 13` · `md 14` · `lg 16` · `xl 20` · `2xl 24` · `3xl 30` · `num-lg 26` |
| Weights | `--weight-` | `regular 400` · `medium 500` · `semibold 600` · `bold 700` |
| Line height | `--leading-` | `tight 1.2` · `snug 1.35` · `normal 1.5` · `relaxed 1.6` |
| Letter spacing | `--tracking-` | `tight` · `normal` · `caps 0.06em` |
| Spacing | `--space-` | `0` · `px` · `0-5 2` · `1 4` · `1-5 6` · `2 8` · `3 12` · `4 16` · `5 20` · `6 24` · `8 32` · `10 40` · `12 48` |
| Radius | `--radius-` | `xs 2` · `sm 4` · `md 6` · `lg 10` · `full` |
| Borders | `--border-width-` | base `1` · `strong 2` · `accent 3` |
| Control heights | `--control-` | `sm 28` · `md 36` · `lg 40` |
| Icon sizes | `--icon-` | `sm 14` · `md 16` · `lg 20` · `xl 28`, stroke `1.75` |
| Layers | `--z-` | `base` · `sticky` · `dropdown` · `overlay` · `popover` · `modal` · `toast` · `tooltip` |
| Motion | `--duration-` / `--ease-` | `fast 120` · `normal 160` · `slow 240` ms; `standard`, `enter`, `exit` |
| Layout | various | `--topbar-h 52`, `--statusbar-h 40`, `--placebar-h 44`, `--sidebar-w 192`, `--sidebar-w-collapsed 56`, `--rail-w 156`, `--content-max 1040`, `--content-wide 1320`, `--page-pad-x/y`, `--dialog-sm/md/lg`, `--drawer-w` |
| Color | `--color-` | see [foundations/colors.md](foundations/colors.md) |
| Charts | `--chart-` | `1`–`4`, `context`, `grid`; see [components/data-visualization.md](components/data-visualization.md) |
| Elevation | `--shadow-` | `sm` · `md` · `lg` |

## Naming

Semantic first: `--color-text-muted`, not `--slate-400`. A token says what it is
for, so a theme can change its value without touching any screen.

## Compatibility aliases

`tokens.css` ends with short aliases (`--bg`, `--panel`, `--line`, `--muted`,
`--sunrise`…) kept for map pins and the Scraper builder frame background.
New code uses the `--color-*` names. The aliases point at semantic tokens, so
they follow the theme.

## Changing a token

1. Change the value in both theme blocks when it is a color.
2. Run `pnpm test`: `contrast.test.ts` checks every text color on every surface
   in both themes (AA 4.5:1), the focus ring (3:1), and button text.
3. For chart colors, run the palette validator (see the data-visualization page).
