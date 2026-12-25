# Architecture

```
src/
  design/        tokens.css · base.css · components.css · layout.css · kit.tsx · icons.tsx · chart.tsx
  i18n/          t(), tn(), fmtDate · fr.ts · i18n.test.ts (fails on any missing French string)
  backend/       index.ts (the only door to Rust: api.*, on(), dialogs) · types.ts (mirrors serde structs)
  domain/        sectors · providers · mail presets · templates · cv/ (pdf/docx text, FR/EN parser + tests)
  ui/            shared pieces: AiSetup, MailSetup, ProfileForm, CvImport, AreaPicker, TagInput, useData, format
  screens/       one file per screen + labels.ts (code → English label) + screens.css
  store.ts       navigation, profile, live tasks, pause state, dataVersion
src-tauri/src/   Rust core: db, sources/*, normalize, classify, scoring, search, outreach, mail, ai, browser, compliance, export, scheduler
```

- Screens never import `@tauri-apps/api`; they call `api.*`.
- `useData` reloads when `dataVersion` changes (bumped when a background task finishes).
- No hardcoded colours or sizes in screens: tokens only.
