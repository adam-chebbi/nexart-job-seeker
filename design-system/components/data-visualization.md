# Data visualization

Visuals exist only where they answer a question with real data.

| Visual | Question | Code |
|---|---|---|
| **Map of companies** | Where are the employers that match me? | [`MapView.tsx`](../../src/screens/MapView.tsx) |
| Sent per day (bars) | Am I keeping a steady, healthy pace? | `BarChart` in [`chart.tsx`](../../src/design/chart.tsx), Today screen |
| Breakdown bars | Which sectors and areas dominate my list? | `.breakdown` in [`screens.css`](../../src/screens/screens.css) |
| Match score | How well does this company fit me? | [`ScoreBadge.tsx`](../../src/screens/ScoreBadge.tsx) |

## Map
- OpenStreetMap tiles (allowed in the CSP); Leaflet loaded lazily.
- Pins are HTML markers styled by tokens: fill = match tier (success ≥70,
  secondary 40–69, muted <40); ring = HR contact known; accent border =
  already applied/replied/interview. A legend is always visible.
- Clusters show a count, never colour alone. Every pin has a title and opens
  the company drawer; the same filters drive list and map.

## Score
A number plus a short bar (never colour alone), `title` gives "n/100".

## Bars
One series, one axis, value on hover, a table view toggle, colours from `--chart-*`.
