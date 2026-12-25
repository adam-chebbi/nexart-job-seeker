# Nexart Job Seeker

A Windows desktop app for finding employers in **Tunisia or France**,
checking where every fact comes from, and sending careful spontaneous
applications. Personal use, not for sale.

## Download
Windows installer: [latest release](https://github.com/adam-chebbi/nexart-job-seeker/releases/latest)
(the `.exe` is recommended). Installed copies update themselves.

## Updates
The app checks GitHub releases 20 s after it starts and every 6 hours. With
"Install updates automatically" on (Settings → App, the default) and nothing
running, a new version installs after a 15 s countdown you can cancel, then
restarts. Updates are signed; your data folder is never touched.

To publish a new version: `pnpm release 0.2.0`. That sets the version, commits,
tags `v0.2.0` and pushes; the Release workflow builds the installers and
`latest.json`. The update-signing key lives outside the repository and in
the repository secrets `TAURI_SIGNING_PRIVATE_KEY` /
`TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Losing it means installed copies can no
longer update themselves.

## Health monitor
Every installed copy checks itself every 15 minutes: database, internet,
sources, email, AI, automation, updates, and errors. A crash or an unclean
exit is detected on the next start and shown (with a Windows notification).
The status bar always shows the level. Today → Health lists the checks and the
error log; "Report on GitHub" opens a pre-filled issue with personal details
masked. Nothing is sent automatically.

## Run

```
pnpm install
pnpm tauri dev        # development (Vite on port 1430 + Rust)
pnpm tauri build      # installer in src-tauri/target/release/bundle
pnpm verify           # TypeScript check + tests (front end)
cd src-tauri && cargo test && cargo clippy --all-targets -- -D warnings
```

Needs Rust (stable), Node 22+, pnpm, and WebView2 (built into Windows 11).
Browser automation uses an installed Chrome, Edge or Brave.

## First start
The onboarding asks for: country → governorate / département → your CV
(PDF, DOCX or TXT; read locally in French or English, you confirm each field)
→ what you look for → free AI (optional) → email (optional, app password) →
the respect promises → start.

## Where things are
| Place | What |
|---|---|
| Today | Overview, Live activity (every background task, its reason, log, Stop; the automation browser live), Health (checks, error log, crash detection, report on GitHub) |
| Find | Companies and map, job offers, tenders and news |
| Apply | Applications (prepare → review → queue → sent and replies), CV and letter suggestions |
| Sources | Source manager, scraper builder, import and export (Excel, CSV, JSON) |
| Settings | Profile, AI providers, email, compliance center, AI usage |

Ctrl+K searches everything, Ctrl+Shift+P pauses all automation, `?` lists shortcuts.

## Keys and passwords
Settings → AI providers: paste a free key (Groq, Google AI Studio, OpenRouter
free models, Mistral, Cerebras, GitHub Models…) or use a local Ollama / LM Studio.
Settings → Email: choose your provider and paste an **app password**.
All secrets go to Windows Credential Manager, never to the database.

## More
- [docs/architecture.md](docs/architecture.md): how the parts fit
- [docs/sources.md](docs/sources.md): what is collected, from where, under what rules
- [docs/compliance.md](docs/compliance.md): consent, retention, opt-outs, deletion, audit
- [design-system/](design-system/): the design kit and its audit

## License
[MIT](LICENSE) © 2026 Adam CHEBBI.
