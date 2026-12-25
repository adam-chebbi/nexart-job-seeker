# Navigation

Five places (Alt+1…5), each with two or three screens as tabs. Defined once in
[`src/screens/nav.ts`](../../src/screens/nav.ts), drawn by
[`Shell.tsx`](../../src/screens/Shell.tsx).

| Place | Screens |
|---|---|
| Today | Overview · Live activity · Health |
| Find | Companies and map · Job offers · Tenders and news |
| Apply | Applications · CV and letter |
| Sources | Source manager · Scraper builder · Import and export |
| Settings | Profile, AI and email · Compliance center · AI usage |

Each place remembers its last screen. The company drawer opens over any screen.
Ctrl+K reaches everything; `?` lists shortcuts. A screen can be opened with an
argument (e.g. companies selected on the map → Applications, prepared).
