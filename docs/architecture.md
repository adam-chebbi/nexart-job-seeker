# Architecture

```
React UI (src/) ──invoke/events──► Rust core (src-tauri/src/)
                                     ├─ sources/   connectors: open data APIs, Wikidata, GDELT, web search, RSS, OSM, crawler (rules), packs
                                     ├─ normalize  dedup + entity matching (legal ids, domain, name+place, fuzzy)
                                     ├─ classify   sector, role, kind (rules first, AI only for leftovers)
                                     ├─ scoring    match score + human reasons
                                     ├─ search     SQLite FTS5 over companies, contacts, jobs, tenders, news
                                     ├─ outreach   campaigns → drafts → approval → paced queue → follow-ups
                                     ├─ mail       SMTP send (lettre), IMAP reply/bounce check
                                     ├─ ai         free-provider chain, rest on limits, cache, budget
                                     ├─ browser    CDP automation with live frames and take-over
                                     ├─ compliance retention, opt-outs, deletion requests, consents, audit
                                     ├─ export     xlsx / csv / json
                                     ├─ scheduler  daily/weekly/monthly runs, sending window, inbox checks
                                     ├─ health     checks, error log, crash and unclean-exit detection
                                     ├─ updates    signed self-update from GitHub releases
                                     └─ db         one SQLite file (WAL), provenance table "evidence"
```

## Data
Companies, Contacts, Jobs, Tenders, Signals (news, changes), Sources, Runs,
Evidence (field → value → source → url → time → quote), History (every change),
Messages and Campaigns, Opt-outs, Consents, Audit log.

## Token economy
1. Rules before AI (CV parser, sector/role rules, templates).
2. AI answers cached 14 days by prompt hash.
3. Token-saver levels trim inputs; a daily budget stops AI use.
4. Free-only mode; on a rate or quota error the model rests and the next one in the chain answers.

## Events
`activity` (task start/step/log/end), `browser-frame` (live view), `tray-pause`, `health` (level and problems), `update-available`.
