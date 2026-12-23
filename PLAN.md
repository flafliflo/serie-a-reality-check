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

## Milestone: four competitions on one site

**Goal.** Serie A, Premier League, Bundesliga and Champions League with the same pages and the same depth, without
losing the overview, and with addresses that search engines can read.

- **Overview.** One switch for the competition in the header, always in the same place. Below it every competition has the
  same pages. The front page shows all four at a glance: leader, biggest surprise, next big game. A club that plays in two
  competitions links to its other page.
- **Addresses.** Real paths instead of `#/…`: language, competition, page, id. `xtask` writes one small HTML file per page
  with title, description, readable text, language links and structured data, plus `sitemap.xml`. The app takes over once
  it has loaded. Old `#/…` links are redirected. The base address is one constant, so an own domain can follow later.
- **Loading.** Each competition has its own data file. Changing the competition is a normal page load, the program itself
  comes from the browser's cache.
- **Data.** `data/<competition>/…`, one rule set per competition (number of clubs, tie-breakers, zones).

| Competition | Fixtures, results, scorers | Player statistics | Past seasons |
| --- | --- | --- | --- |
| Serie A | as before | Italian Wikipedia | openfootball |
| Premier League | English Wikipedia, openfootball, checked against OpenLigaDB | English Wikipedia club seasons, all 20 | openfootball |
| Bundesliga | OpenLigaDB, checked against openfootball | English Wikipedia club seasons, all 18 | openfootball |
| Champions League | OpenLigaDB | club seasons where we have them, otherwise goals only | OpenLigaDB, openfootball |

- **Model.** The same model per league, tuned and checked per league. For the Champions League one joint fit over the
  domestic leagues and past European games, because clubs of different leagues rarely meet. Then the league phase and the
  knockout rounds are simulated.
- **Order.** 1 rules and data per competition, 2 Bundesliga and Premier League, 3 addresses, switch and front page,
  4 Champions League, 5 crests, videos, stadiums, 6 the model itself: measure, compare candidates, keep only what is better
  on past seasons.
- **Done when** every league passes the same checks as Serie A, one failing source never blocks another competition, and
  every page is reachable from the sitemap.

### Step 3: addresses, switch and front page

Built on the branch `four-competitions`. It covers Serie A, Premier League and Bundesliga; the Champions League joins with step 4.

- Address: base / language / competition / word of the page / readable name. `BASE` and `ORIGIN` in `crates/model/src/address.rs` are the only place to change for an own domain.
- `duel` and `forecast` keep their choices after a `?`, so one file is enough for each: `duell/?harry-kane/dortmund/away`, `prognose/?play`.
- `index.html` has a `<base href>`, so the relative files (`./logos/…`) keep working. The router uses the History API and only takes over links
  within the same competition and language. Another competition is a normal page load on the same kind of page.
- Every page carries the names of all data files. The app picks one from the address; without a competition it opens the overview.
- `404.html` is the same app, so unknown addresses still lead somewhere. Old `#/team/LAZ` links go to the Serie A page.
- Changing the language changes the address, the entry stays the same. A language in the address wins over the saved one.
- A slim row with all competitions stands above the menu on every page. It scrolls away, the menu stays.
- The front page shows the crests of one competition after the other, then leader, title favourite, biggest surprise and next big game of each.
  Its data is a small file of its own (`Glance`), so it does not load any competition.
- The menu hides Transfers and Moments where a competition has none yet. Live scores are asked for in the Serie A only.
- `xtask` writes one HTML file per page and language (`crates/xtask/src/pages.rs`), `sitemap.xml` and `robots.txt`. Players who left are not in the sitemap.
- What differs per competition stands in `crates/model/src/rules.rs` (bans, play-off, division below) and `glance.rs` (derbies).

Known gaps of the new competitions: no yellow cards and no goals conceded by goalkeepers in the sources, no appearances for eight Bundesliga clubs
until their match statistics are fetched, no crests, videos and stadiums before step 5.

`tools/checks/sweep.mjs` opens pages of every competition in three languages in a headless browser and reports errors and dead links. The other scripts there
still use the old `#/` addresses, and all of them the path of Edge on Windows. `leaguecheck.py` checks tables, players and accuracy of each competition.

## Milestone: players who stand out

**Goal.** After every update the site finds by itself the players worth a look, with the reason in numbers.

- **Surprise:** many more goals than predicted, and unlikely to be chance (tail probability).
- **Slump:** a regular who scores far less than predicted, or whose place in the line-up is shrinking.
- **Does not fit the style:** a signing or forward whose record at earlier clubs is much better than here, at a club whose figures (possession, shots, crosses won from corners) differ from what he had. Free data only allows a rough reading, and the page says so.
- Checked on past seasons before it goes live: do flagged surprises and slumps move back towards the prediction more often than the rest?
