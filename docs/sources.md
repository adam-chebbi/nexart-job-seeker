# Sources

| Kind | France | Tunisia |
|---|---|---|
| Official APIs (read directly) | Annuaire des Entreprises (Sirene + RNE, with executives; investors 64.30Z/66.30Z), BODACC (new companies, insolvency notices), France Travail offers (your free key), BOAMP tenders, Annuaire de l'administration | data.gov.tn dataset discovery |
| Whole web, free | Wikidata (companies, CEOs, founders, website, head office; CC0), GDELT (news from websites worldwide, no key), Web search through your own SearXNG or Brave's free plan (keeps employers' own sites) | same |
| Institutional sites (crawler) | — | APII industrial directory, Startup Act labelled startups, TUNEPS procurement |
| Company websites (crawler) | Home, contact, careers, team/leadership, legal pages: HR emails, hiring pages, and the founders, executives, HR and engineering managers the company names itself | same |
| Maps | OpenStreetMap; Google Places with your own key | same |
| News (RSS) | L'Usine Nouvelle, Maddyness, JDN, FrenchWeb, EU-Startups, Les Échos, L'Usine Digitale | ilboursa, WMC, Business News, La Presse, L'Economiste Maghrébin, TAP, Leaders |
| Your exports (Import) | Pharow, Dataprosp, Top Management, CERCOMM, FrenchFounders or any CRM export: names, roles, emails map to contacts | Charika Pro or any export |
| Assisted (links you open) | LinkedIn (jobs, recruiters, decision-makers, talent acquisition), Indeed, Welcome to the Jungle, APEC, HelloWork, Meteojob, Societe.com, Pappers, Infogreffe, Société Ninja, INPI, France Invest, Bpifrance, Google searches for leadership pages, incubators, associations, speakers, annual reports | LinkedIn, Tanitjobs, Keejob, Option Carrière, ANETI, RNE, Pages Jaunes, Go Africa Online, Charika, Tunisie Index, Worku, Startup Tunisia, The Pulse Africa, engineers directory, Google searches for leadership pages, incubators, university centres, chambers of commerce, UTICA/CONECT, speakers, annual reports |

Why some are only assisted: their terms forbid automated copying, they are paid
databases, or their terms could not be checked. A directory you have checked can
become an automatic source through the Scraper builder (robots.txt still applies).
Already covered officially: INPI, Infogreffe and Pappers republish the RNE,
which the Annuaire des Entreprises gives for free with executives.

People: only names and titles a company or an official register publishes are
kept, with the exact page as their source, and only for roles that decide or
hire (HR, recruiters, founders, executives, hiring managers). BODACC notices
about sole traders name private individuals and are skipped. Email addresses
are never guessed.

Rules the crawler always follows: robots.txt obeyed, at least 2 s between
requests to one host, a clear user agent, no login walls, no CAPTCHAs bypassed.

Tunisia has far fewer open APIs than France, so expect more imports and
builder-made sources there.

## Everything here is free
No source needs a paid plan. Keys, where asked, are free: France Travail
(francetravail.io), Brave Search (free plan) and Google Places (monthly free
allowance; optional). Wikidata, GDELT, BODACC, the Annuaire des Entreprises,
OpenStreetMap, data.gov.tn and the RSS feeds need no key at all. SearXNG is
free software you run yourself.
