# Quality checklist and audit

## Checklist (every screen)
- [ ] Tokens only (no raw colours/sizes) · works in dark and light
- [ ] Every string in `t()` with a French entry (test enforced)
- [ ] Keyboard: reachable, visible focus, Esc closes, no traps except modals
- [ ] Empty, loading, error states present and actionable
- [ ] Destructive/outward actions confirmed with exact facts
- [ ] Automation visible in Live activity with why + stop
- [ ] Provenance visible for any fact shown about a company or person

## Audit — first release (Dec 2026)
| Area | Result |
|---|---|
| Contrast | `contrast.test.ts` passes for both themes (text ≥ 4.5:1, UI ≥ 3:1) |
| i18n | 827 strings, all translated; placeholders checked |
| Type safety | `tsc --noEmit` clean, strict mode |
| Core tests | 44 Rust tests (robots, dedup, scoring, outreach, mail, retention…), clippy `-D warnings` clean |
| CV reader | 7 tests on French and English CVs |
| Known gaps | No screen-reader pass with NVDA yet; map pins are mouse/keyboard focusable via Leaflet but the list view is the accessible equivalent; RTL (Arabic) not offered in this release |
