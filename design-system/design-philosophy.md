# Design philosophy

Nexart Job Seeker is a working tool for a stressful moment in someone's life.
It must feel calm, honest and in control — never like a growth-hacking bot.

## 1. Show the source, always
Every fact about a company carries where it came from, when, and the exact
words. The drawer's "Facts and sources" tab is the heart of the product:
a value with two different sources says "Sources differ" instead of choosing
silently. Scores explain themselves ("In your area", "HR email known").

## 2. Automation you can watch and stop
Anything the app does on its own appears in **Live activity** with its title,
current step, *why* it runs, its log, its token use and a Stop button. The
status bar always says what is happening. One switch (sidebar, tray, Ctrl+Shift+P)
pauses everything. The automation browser can be watched live and taken over.

## 3. Nothing leaves without consent
No email is sent before the person approves it. Sending is slow, inside office
hours, with a warm-up. Opt-outs are permanent. Sites that forbid robots are
links the person opens, never scraped.

## 4. Work without AI, better with free AI
Rules do the job first (CV reader, sector rules, templates). AI is optional,
free-only by default, cached, budgeted, and switches models when one runs out.

## 5. Quiet interface, loud only for what needs you
Night/dawn neutrals, one accent (sunrise) reserved for "needs you": drafts
to review, counts. No gradients, no decorative illustration, no stacked
shadows. Density suits long sessions: compact tables, 14 px body.

## 6. Bilingual by construction
Every string goes through `t()`; a test fails the build if a French entry is
missing. Dates and numbers follow the interface language. CVs are read in
French or English.
