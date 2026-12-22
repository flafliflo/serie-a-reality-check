# Serie A 2026/27: Prediction vs Reality

Plan, 22 December 2026.

## Goal

A public website that answers three questions:

1. How is each team doing compared with what was predicted before the season?
2. How will the season end?
3. How is each player likely to do against a chosen opponent?

## Data sources checked

| Source | What it has | Decision |
| --- | --- | --- |
| Italian Wikipedia API | Appearances, goals and cards for players at **all 20 clubs**, squads with positions, match boxes with dates and scorers, plus 2025/26 player data. Clubs' pages edited within days | **Main source**, with attribution (CC BY-SA) |
| English Wikipedia API | Results grid with all 160 results so far | **Use** as a cross-check |
| openfootball | Fixtures and past seasons, public domain. This season's results stop at 20 Sept | **Use** for history and fixtures |
| API-Football | Needs an account and key; its pricing and terms pages blocked my check | Not needed |
| football-data.org | Free Serie A tables and fixtures, but its pricing page lists no player data on the free plan | Backup for results |
| ESPN endpoints | Live tables and squads | **Rejected**: terms ban automated access and public redisplay |
| football-data.co.uk | Results, odds, match xG | **Rejected**: private individuals only, not for automated bots or AI products |
| Understat | Player xG | **Rejected**: returned an error page for this season |

### Player data: decided

All players at all 20 clubs, from Italian Wikipedia. In a spot check of 17 clubs, player goals were within a few
goals of each club's league total, the usual gap being own goals. No key and no cost.

## Prediction model

**Compared:** Elo (simple, but no scorelines), Dixon-Coles (models goals, so it gives scorelines, tables and
player projections), and machine learning (needs richer data than we can license).

**Choice: Dixon-Coles with recent matches weighted more, plus 10,000 season simulations.** Published
comparisons find Elo and Dixon-Coles close in accuracy, so Elo is kept as a benchmark.

- **Pre-season prediction:** uses only matches before 22 August 2026, then is frozen. The site will say it was
  reconstructed in December, not published in August.
- **Updated prediction:** adds this season's results; gives title, top-four and relegation chances.
- **Outperformance:** actual points minus the points expected from the fixtures already played, with the
  chance of doing that well by luck.
- **Promoted teams:** start from a promoted-team average with higher uncertainty.
- **Player vs opponent:** goals per appearance from this season and last, pulled toward the average for the position when there are few
  games, then adjusted for the opponent's defence and home advantage. Shown as a chance of scoring
  with a confidence label.
- **Player outperformance:** goals compared with the expectation for position, playing time and team.

**Limits:** no xG, injuries, transfers or lineups. The source counts appearances, not minutes,
so a late substitute counts the same as a starter. The site will say this.

## Website

| View | Content |
| --- | --- |
| Season | Predicted vs actual position for all 20 teams, with biggest over- and underperformers |
| Forecast | Final table with the range of likely finishes and title, top-four and relegation chances |
| Team | Points against expectation by matchday, remaining fixtures, squad |
| Players | Search and rank players by performance against expectation |
| Matchup Lab | Pick a player and any opponent, home or away, and see the projection and what drives it |
| Method | Model accuracy, sources, limits and last update |

Works on phone and desktop, by keyboard, in light and dark. Uses club names and colours, not
official logos or player photos, which are protected.

## Architecture

```
GitHub Actions (scheduled) -> Python pipeline -> checked JSON files -> static site -> GitHub Pages
```

- **Pipeline:** Python with numpy and scipy. **Site:** Vite, React, TypeScript. No server, no database.
- **Updates every matchday, automatically.** A job checks for new results several times every day, so weekend and
  midweek rounds are both covered, and republishes when something changed. It is not second-by-second: results
  appear once Wikipedia editors have entered them, and scheduled GitHub runs can start late.
- Each completed matchday is saved, so the site can show how predictions moved over the season.
- Wikipedia limited me during testing when I made separate requests, so club pages are fetched in one batch.
- If a source fails or data looks wrong, the last good version stays online with its date shown.

## Milestones

Codex implements each milestone; Claude reviews the changes and runs the checks.

1. **Data:** fetch, parse and validate. Done when points and goals match the published table for all 20 teams.
2. **Model:** ratings, simulation, backtest. Done when tested on past seasons without future data and compared
   with Elo and a simple base-rate forecast. The result is published even if the model does not win.
3. **Player projections.** Done when small samples behave sensibly and missing data is labelled.
4. **Website.** Done when all views work on real data at phone and desktop sizes, with no console errors.
5. **Launch:** repository, scheduled updates, GitHub Pages. Done when the public address works and one automatic
   update has succeeded.

## Main risks

| Risk | Response |
| --- | --- |
| Wikipedia is edited by hand and may contain errors | Cross-check results against the league table; reject inconsistent updates |
| openfootball files vary in format and one past season is missing results | Validate each season; report or exclude gaps |
| Readers treat projections as certain | Show ranges and confidence, never a bare number |

## GitHub

New public repository, suggested name `serie-a-reality-check`. Public is needed for free GitHub Pages hosting.
The GitHub command-line tool is not installed on this computer, so it needs a one-time install and sign-in.

## Umbau auf Rust (22. Dezember 2026)

Entscheid des Nutzers: alles, was heute Python und TypeScript ist, wird Rust. HTML, CSS und das kleine von `wasm-bindgen`
erzeugte Ladeskript bleiben, weil Browser sie brauchen. Die bisherige Seite bleibt online, bis die neue gleichwertig ist.

| Teil | Bisher | Neu |
|---|---|---|
| Prognosemodell | `model/` (numpy, scipy) | `crates/model`, läuft auf GitHub und als WebAssembly im Browser |
| Datenabruf | `pipeline/` | `crates/update` |
| Website | `site/` (React) | `crates/web` (Leptos, nur im Browser) und `web/` für HTML, CSS, Logos, Schrift |
| Bauwerkzeug | Vite | `crates/xtask` |

Neu für Besucher: eigene Ergebnisse für kommende Spiele eintragen und 10 000 Saisons live im Browser simulieren.

Reihenfolge und Abnahme:
1. Modell: gleiche geschätzte Parameter wie Python (Abweichung unter 0.001), Wahrscheinlichkeiten im Rahmen des Zufallsfehlers.
2. Website: alle bisherigen Seiten in drei Sprachen, neuer Apple-Look, Handy und Desktop, reduzierte Bewegung.
3. Datenabruf: gleiche JSON-Dateien wie Python aus denselben zwischengespeicherten Seiten.
4. Erst dann `main` ersetzen und Python und React entfernen.
