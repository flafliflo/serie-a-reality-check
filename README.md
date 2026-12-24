# Calciometro

Serie A, Premier League, Bundesliga and Champions League 2026/27: the table predicted before the season against the one that happened, a
forecast of how it ends, and how any player matches up against any opponent.

**Site:** https://flafliflo.github.io/serie-a-reality-check/

## How it works

```
GitHub Actions, six times a day -> crates/update -> data/*.json -> crates/xtask -> dist/ -> GitHub Pages
```

The code is a Rust workspace:

- `crates/update` reads Wikipedia, OpenLigaDB and openfootball, compares the sources and refuses incomplete data. It also collects transfers and careers, runs the model and writes `data/`, one folder per competition. If one competition fails, the others are still updated.
- `crates/model` fits a Dixon-Coles model, simulates 50,000 seasons and projects each player. This runs on GitHub's server.
- `crates/web` is the site, made with Leptos and compiled to WebAssembly. It uses the same model to play the rest of the season 10,000 times live in the browser, with your own picks for the next games.
- `crates/xtask` builds the site into `dist/`, with one HTML file per page and language so that search engines can read it, and serves it on your computer.
- `web/` holds the page, styles, font, photos, video and club crests.

Each league club has a calendar of its upcoming games at `calendar/<lang>/<league>/<club>.ics`.
The RSS feed at `<lang>/feed.xml` compares recent matchday results with the model’s calls.

New data is committed only when something changed, and a scheduled run without new data publishes nothing. If a source
fails or a check does not pass, the last good version stays online.

## Run it

Needs [rustup](https://rustup.rs). It installs the Rust version and the WebAssembly target named in
`rust-toolchain.toml`. Linux also needs `libssl-dev` and `pkg-config`. Windows also needs the Visual Studio C++ build
tools, or the GNU version of Rust, chosen with `rustup set default-host x86_64-pc-windows-gnu`.

```
cargo run --release -p update
cargo run --release -p xtask -- build
cargo run --release -p xtask -- serve
```

The first line fetches new data and can be left out, because `data/` is part of the repository. The site is then on
http://localhost:5190/serie-a-reality-check/. `build quick` compiles faster, for a look while working.

Tests: `cargo test --release -p model -p update` and `cargo test -p web`. To repeat the accuracy check, which rewrites `backtest.json` of a competition:
`cargo run --release -p update -- backtest serie-a`.

The model is explained in [crates/model/README.md](crates/model/README.md), the decisions behind the project in
[PLAN.md](PLAN.md).

## Limits

No injuries, official line-ups, minutes, expected goals, market values or rumours. Line-ups are estimates from
appearances, and the ball paths in the goal animations are schematic. The pre-season prediction was reconstructed in
December 2026 from matches played before 22 August 2026. Accuracy figures are on the site's Method page.

## Sources and licence

Results and player statistics of the Serie A come from [Italian](https://it.wikipedia.org/wiki/Serie_A_2026-2027) and
[English](https://en.wikipedia.org/wiki/2026%E2%80%9327_Serie_A) Wikipedia under
[CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/). They were combined and recalculated, and the files in
`data/` that contain them are shared under the same licence. Page links and revisions are listed in the `season.json` of each folder.
Fixtures and past seasons come from [openfootball](https://github.com/openfootball/football.json), public domain.

Fixtures, results and part of the scorers of the Premier League, the Bundesliga and the Champions League: Data from
[OpenLigaDB](https://www.openligadb.de), licensed under the [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/).
Those of the two leagues were checked against the match reports in the clubs' season articles. The results and dates in
`data/premier-league`, `data/bundesliga` and `data/champions-league` are shared under the same licence. Squads, appearances and scorers there come
from the season articles in the English Wikipedia, under CC BY-SA 4.0.

La Liga is not at OpenLigaDB. Its fixtures come from openfootball, its results from the league table of the
[English](https://en.wikipedia.org/wiki/2026%E2%80%9327_La_Liga) and its dates from the
[Italian](https://it.wikipedia.org/wiki/Primera_Divisi%C3%B3n_2026-2027_(Spagna)) Wikipedia, so `data/la-liga` is shared under
CC BY-SA 4.0. It has no live scores and statistics, because the free plan of Highlightly has too few requests for a fourth league.

Live scores and match statistics come from [Highlightly](https://highlightly.net/football-api/) (free plan, 100 requests a day). The key is the repository secret `HIGHLIGHTLY_KEY`; without it the site works as before. `update -- stats` fills the `statistics.json` of each competition, counts appearances from line-ups for clubs without a table of them and notes the cards of each club’s last game to name likely bans, `update -- live` watches the games of the day and keeps `live.json` on the branch `live`, which holds a single commit.
The `clips.json` of each competition holds the seconds at which each goal starts and ends in the official video of its match. They were noted by watching the videos up to matchday 16; a goal without an entry is not shown in that video, or its match was added later: the page of its scorer then plays the highlights of the whole match.
`videos.json` names the official highlights of each match, from the channels of the league, the clubs and broadcasters: `videos` play on the site (each was started there once), `onlyOnYouTube` are linked. The Champions League counts by the number of the game, because a pairing can come twice.

`web/sw.js` keeps files that rarely change in the visitor's browser, because GitHub Pages allows only ten minutes. Files with a hash in their name never get old, fonts and crests are refreshed in the background.

`data/tour.json` lists the photos shown after a stadium flight: the stands, a landmark and the town, per home club.

Videos and photos are listed with their authors and licences in [web/SOURCES.md](web/SOURCES.md).
Club crests are trademarks of their clubs. Nine of them have no free licence and are not covered by the
licences here. [web/logos/SOURCES.md](web/logos/SOURCES.md) has the details.
The Inter typeface is under the SIL Open Font License.

An independent fan project, not connected to any league or club. Not betting advice.

## Pictures and checks

- `python tools/badges.py` (needs Pillow) draws a plain badge for clubs whose crest we may not show. A crest supplied later takes its place.
- `python tools/crests.py` (needs Pillow) makes the small crests in `web/crests` from the logos in `web/logos`. The build stops if one is missing.
- `node tools/share.mjs` (needs Microsoft Edge) draws the pictures in `web/share` that messengers show next to a link. A test fails if a club has none.
- `cargo run --release -p update -- calls` fills in what the model said before a played game, where it is missing. The updates do it by themselves: a new game keeps the forecast that was on the site before its result, and a stored call never changes.
- `cargo run --release -p update -- check` names games whose result is overdue. When something fails or a result is missing, the update opens a GitHub issue called "The automatic update needs attention" and closes it once everything works again.
