# Serie A reality check

Serie A 2026/27: the table predicted before the season against the one that happened, a forecast of how it ends, and
how any player matches up against any opponent.

**Site:** https://flafliflo.github.io/serie-a-reality-check/

## How it works

```
GitHub Actions, six times a day -> pipeline/ -> model/ -> data/*.json -> site/ -> GitHub Pages
```

- `pipeline/` reads Wikipedia and openfootball, compares the sources and refuses incomplete data. `pipeline.extras` adds transfers and careers.
- `model/` fits a Dixon-Coles model, simulates 10,000 seasons and projects each player. See [model/README.md](model/README.md).
- `site/` is a static React site. See [DESIGN.md](DESIGN.md).

New data is committed only when something changed. If a source fails, the last good version stays online.

## Run it

Needs Python 3.13 and Node 22.

```
pip install -r requirements.txt
python -m pipeline.build_data
python -m pipeline.extras
python -m model.build
cd site
npm ci
npm run dev
```

Tests: `python -m pytest -q`, and `npm test` inside `site`. To repeat the accuracy check: `python -m model.backtest`.

## Limits

No injuries, official line-ups, minutes, expected goals, market values or rumours. Line-ups are estimates from appearances, and the ball paths in the goal animations are schematic. The pre-season prediction was reconstructed in December 2026 from
matches played before 22 August 2026. Accuracy figures are on the site's Method page.

## Sources and licence

Results and player statistics come from [Italian](https://it.wikipedia.org/wiki/Serie_A_2026-2027) and
[English](https://en.wikipedia.org/wiki/2026%E2%80%9327_Serie_A) Wikipedia under
[CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/). They were combined and recalculated, and the files in
`data/` that contain them are shared under the same licence. Page links and revisions are listed in `data/season.json`.
Fixtures and past seasons come from [openfootball](https://github.com/openfootball/football.json), public domain.
Club logos are trademarks of their clubs, see [site/public/logos/SOURCES.md](site/public/logos/SOURCES.md).
The Archivo typeface is under the SIL Open Font License.

An independent fan project, not connected to Lega Serie A or any club. Not betting advice.
