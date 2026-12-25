# System integration

| Feature | How | Where |
|---|---|---|
| Secrets | AI keys, source keys and the mail app password in the OS vault (Windows Credential Manager) via `keyring` | `ai.rs`, `sources/mod.rs`, `mail.rs` |
| Tray | Open, pause/resume automation, quit; the window can close to the tray and keep collecting | [`tray.rs`](../../src-tauri/src/tray.rs) |
| Notifications | "{company} replied", "Follow-ups ready" | [`scheduler.rs`](../../src-tauri/src/scheduler.rs) |
| Files | Native save dialog for exports and access-request exports; CV stored in the app data folder | `@tauri-apps/plugin-dialog` |
| Links | Opened in the default browser (assisted links, sources, offers) | `@tauri-apps/plugin-opener` |
| Automation browser | Installed Chrome/Edge/Brave driven over CDP with its own profile; live frames; "Take over" brings it to the front | [`browser.rs`](../../src-tauri/src/browser.rs) |
| Clipboard | `copyText` with a toast; double click a fact to copy | [`kit.tsx`](../../src/design/kit.tsx) |
| Data folder | One SQLite file + CV; "Open the folder" in Settings | `lib.rs` |
