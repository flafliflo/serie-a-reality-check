# Serie A 2026/27: prediction against reality

Decisions behind the project, as of 22 December 2026. How to run it stands in [README.md](README.md), the look in
[DESIGN.md](DESIGN.md) and the mathematics in [crates/model/README.md](crates/model/README.md).

## Goal

A public website that answers three questions:

1. How is each club doing compared with what was predicted before the season?
2. How will the season end?
3. How is each player likely to do against a chosen opponent?

## Data sources checked

| Source | What it has | Decision |
| --- | --- | --- |
| Italian Wikipedia API | Appearances, goals and cards for players at all 20 clubs, squads, match boxes with dates and scorers, transfers, careers | **Main source**, CC BY-SA |
| English Wikipedia API | Grid with every result | **Used** as a cross-check |
| openfootball | Fixtures and past seasons, public domain | **Used** for history and fixtures |
| API-Football, football-data.org | Need an account; no player data on football-data.org's free plan | Not needed |
| ESPN, football-data.co.uk | Tables, results, odds | **Rejected**: their terms rule out automated access or this use |
| Understat, Transfermarkt, FotMob, SofaScore, FBref | xG, market values, rumours | **Rejected**: found no licence that allows reuse |

There is no free source for expected goals, market values, rumours, injuries or minutes this season. The site says so.

## Model

Dixon-Coles with recent matches weighted more, then 50,000 simulated seasons. Elo is kept as a benchmark and is almost as
good. The pre-season prediction uses only matches before 22 August 2026 and says that it was reconstructed in December.
Player projections start from the average for the position and move with last season and this one.

## Architecture

```
GitHub Actions, six times a day -> crates/update -> data/*.json -> crates/xtask -> dist/ -> GitHub Pages
```

Everything except HTML, CSS and the small loader written by `wasm-bindgen` is Rust. The first version used Python and
React. It was replaced once the Rust model gave the same parameters (difference below 0.001) and the Rust updater the
same data from the same pages. One model now serves both the server and the live simulation in the browser.

- No server and no database. If a source fails or a check does not pass, the last good version stays online.
- Results appear once Wikipedia's editors have entered them, not second by second. Scheduled runs can start late.
- Club pages are fetched in batches, because Wikipedia limits many single requests.

## Pictures and clips

- Opening scenes: freely licensed videos from Wikimedia Commons, edited, with the odds drawn on top.
- Serie A clips: official videos in YouTube's own player, loaded only after a click. Nothing is copied.
- Crests: the current logo where we have a file, otherwise a former crest or a drawing of our own. A file for a club can
  be placed in `web/logos/`.

## Main risks

| Risk | Response |
| --- | --- |
| Wikipedia is edited by hand and may contain errors | Sources are compared, inconsistent updates are refused |
| A club page changes its layout | Its last good values stay until it can be read again |
| Readers take estimates for facts | Ranges, plain words and a Method page |
| A clip disappears or is blocked in a country | Every clip also links to YouTube |

## Milestone: every match as a flight into its stadium

**Goal.** Open a match and the camera drops from space to Italy, to the city, into the stadium. There the official
highlights play at full width, followed by goals and statistics. During a match a panel shows the live score.

- **Flight.** WebGL2 in Rust. NASA Blue Marble, Copernicus Sentinel-2, then buildings and streets from OpenStreetMap
  with a stadium modelled on its real outline. Starts only after a click, can be skipped, and reduced motion goes
  straight to the video.
- **Short film.** After the landing, free photos of the stands, a landmark and the town with a moving camera, then the video.
- **Video.** YouTube's own player, nothing drawn over it, started only once it is visible. Matches are paired with
  videos of the league's channel by club names and score. Automatic pairing uses the YouTube Data API, whose key stays
  in the repository's secrets; YouTube's rules exclude its feed and search pages for scripts.
- Live: a GitHub Actions job polls Highlightly on match days with a key kept as a repository secret
  and publishes `live.json` on its own branch. The free plan allows 100 requests a day, so scores
  refresh every five to ten minutes. Wikipedia stays the record of final results.
- **Done when** every played match opens with flight and score, a match without a video says so, and nothing breaks
  without the keys.
