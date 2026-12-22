# Calciometro

Serie A 2026/27: the table predicted before the season against the one that happened, a forecast of how it ends, and
how any player matches up against any opponent.

**Site:** https://flafliflo.github.io/serie-a-reality-check/

## How it works

```
GitHub Actions, six times a day -> crates/update -> data/*.json -> crates/xtask -> dist/ -> GitHub Pages
```

The code is a Rust workspace:

- `crates/update` reads Wikipedia and openfootball, compares the sources and refuses incomplete data. It also collects transfers and careers, runs the model and writes `data/`.
- `crates/model` fits a Dixon-Coles model, simulates 50,000 seasons and projects each player. This runs on GitHub's server.
- `crates/web` is the site, made with Leptos and compiled to WebAssembly. It uses the same model to play the rest of the season 10,000 times live in the browser, with your own picks for the next games.
- `crates/xtask` builds the site into `dist/` and serves it on your computer.
- `web/` holds the page, styles, font, photos, video and club crests.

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
http://localhost:5190.

Tests: `cargo test --release -p model -p update` and `cargo test -p web`. To repeat the accuracy check, which rewrites `data/backtest.json`:
`cargo run --release -p update -- backtest`.

The model is explained in [crates/model/README.md](crates/model/README.md), the decisions behind the project in
[PLAN.md](PLAN.md).

## Limits

No injuries, official line-ups, minutes, expected goals, market values or rumours. Line-ups are estimates from
appearances, and the ball paths in the goal animations are schematic. The pre-season prediction was reconstructed in
December 2026 from matches played before 22 August 2026. Accuracy figures are on the site's Method page.

## Sources and licence

Results and player statistics come from [Italian](https://it.wikipedia.org/wiki/Serie_A_2026-2027) and
[English](https://en.wikipedia.org/wiki/2026%E2%80%9327_Serie_A) Wikipedia under
[CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/). They were combined and recalculated, and the files in
`data/` that contain them are shared under the same licence. Page links and revisions are listed in `data/season.json`.
Fixtures and past seasons come from [openfootball](https://github.com/openfootball/football.json), public domain.

Live scores and match statistics come from [Highlightly](https://highlightly.net/football-api/) (free plan, 100 requests a day). The key is the repository secret `HIGHLIGHTLY_KEY`; without it the site works as before. `update -- stats` fills `data/statistics.json`, `update -- live` watches the games of the day and keeps `live.json` on the branch `live`, which holds a single commit.
`data/clips.json` holds the seconds at which each goal starts and ends in the official video of its match. They were noted by hand up to matchday 16; a goal without an entry simply has no button.

`data/tour.json` lists the photos shown after a stadium flight: the stands, a landmark and the town, per home club.

Videos and photos are listed with their authors and licences in [web/SOURCES.md](web/SOURCES.md).
Club crests are trademarks of their clubs. Nine of them have no free licence and are not covered by the
licences here. [web/logos/SOURCES.md](web/logos/SOURCES.md) has the details.
The Inter typeface is under the SIL Open Font License.

An independent fan project, not connected to Lega Serie A or any club. Not betting advice.
