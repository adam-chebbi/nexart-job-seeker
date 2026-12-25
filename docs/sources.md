# Sources

| Kind | France | Tunisia |
|---|---|---|
| Official APIs | Annuaire des Entreprises (Sirene, incl. investors 64.30Z/66.30Z), France Travail offers (your free key), BOAMP tenders, Annuaire de l'administration | data.gov.tn dataset discovery |
| Institutional sites (crawler, robots.txt obeyed) | — | APII industrial directory, Startup Act labelled startups, TUNEPS procurement |
| Maps | OpenStreetMap offices and workplaces; Google Places with your own key | same |
| News (RSS) | L'Usine Nouvelle, Maddyness, JDN | ilboursa, WMC, Business News, La Presse, L'Economiste Maghrébin |
| Company sites | Careers / contact pages, rules made in the Scraper builder | same |
| Manual | CSV / JSON / Excel import with column mapping | same |
| Assisted (links you open) | LinkedIn, Indeed, Welcome to the Jungle, APEC, La Bonne Boîte, Google | LinkedIn, Tanitjobs, Keejob, Option Carrière, emploi.nat.tn, RNE, Google |

Rules the crawler always follows: robots.txt obeyed, at least 2 s between
requests to one host, a clear user agent, no login walls, no CAPTCHAs bypassed.

Tunisia has far fewer open APIs than France, so expect more imports and
builder-made sources there.
