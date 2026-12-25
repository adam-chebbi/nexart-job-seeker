# Nexart Job Seeker — Design System

The visual and interaction language of Nexart Job Seeker, a Windows desktop
app (Tauri 2 + React 19) that helps one person find employers in Tunisia or
France, trust where every fact comes from, and send careful spontaneous
applications.

It shares its tokens, brand and component kit with Nexart HQ (same family,
same quality bar) and adds what a data-heavy job search needs: provenance,
live automation monitoring, a map, a review queue.

| Read | For |
|---|---|
| [design-philosophy.md](design-philosophy.md) | The few principles every screen follows |
| [design-tokens.md](design-tokens.md) | Every token, where it lives, how to add one |
| [foundations/](foundations/) | Colour, type, spacing, shadows, borders, icons, accessibility |
| [desktop/](desktop/) | Window, navigation, keyboard and mouse, OS integration |
| [components/](components/) | Buttons, forms, tables, dialogs, navigation, feedback, data viz |
| [layouts/](layouts/) | Dashboard, listing, details, forms |
| [themes/](themes/) | Dark (default) and light |
| [implementation/](implementation/) | Code architecture, component rules, quality checklist and audit |

Source of truth in code:

- Tokens: [`src/design/tokens.css`](../src/design/tokens.css)
- Kit (React): [`src/design/kit.tsx`](../src/design/kit.tsx), icons in [`icons.tsx`](../src/design/icons.tsx)
- Component CSS: [`components.css`](../src/design/components.css), shell in [`layout.css`](../src/design/layout.css)
- Screen CSS: [`src/screens/screens.css`](../src/screens/screens.css) (tokens only)
