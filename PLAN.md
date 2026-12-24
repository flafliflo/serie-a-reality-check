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
  be placed in `web/logos/`, followed by `python tools/crests.py` and `node tools/share.mjs`.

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
- `index.html` has a `<base href>`, so the relative files (`./crests/…`) keep working. The router uses the History API and only takes over links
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

### Step 4: Champions League

- Strengths: `crates/model/src/european/ratings.rs`, one slow model over all clubs and leagues, learned from domestic and European games since 2021.
  Its constants are found again by `cargo test --release -p update tune -- --ignored --nocapture`. Accuracy: `data/champions-league/backtest.json`.
- `cargo run --release -p update -- europe` fetches, simulates and writes the folder in one step; a failure leaves the old files alone.
- `crates/model/src/cup.rs` is the shape the website reads, `crates/xtask/src/cup.rs` puts it together, `crates/web/src/pages/cup.rs` draws it.
  Clubs of our own leagues keep the name and address they have there and link to their league page.
- There are no letter badges any more: a club without a logo file shows nothing. The pages go online when every club has its crest: `SHOWN` in `crates/model/src/cup.rs`.

## Milestone: players who stand out

**Goal.** After every update the site finds by itself the players worth a look, with the reason in numbers.

- **Surprise:** many more goals than predicted, and unlikely to be chance (tail probability).
- **Slump:** a regular who scores far less than predicted, or whose place in the line-up is shrinking.
- **Does not fit the style:** a signing or forward whose record at earlier clubs is much better than here, at a club whose figures (possession, shots, crosses won from corners) differ from what he had. Free data only allows a rough reading, and the page says so.
- Checked on past seasons before it goes live: do flagged surprises and slumps move back towards the prediction more often than the rest?

## Milestone: the flight as a film (target 10/10)

**Where it stands.** The live flight is drawn by the browser: recognisable, but it looks like a model kit. The satellite picture is a blurred square, the roofs are plain, the crowd is dots, one moment shows only grey.

**Decision.** Each ground gets one short film, made once in Blender and played as a normal video. A film may take seconds per picture, a browser has a few milliseconds. It also runs on every phone. The live drawing stays as the fallback until a ground has its film.

| Way | Look | Verdict |
|---|---|---|
| Improve the live drawing | 6 to 7 | limited by phones |
| Google's photorealistic 3D map | very real by day | recording is only allowed as a promotional clip of up to 30 seconds, not as part of the site; live it needs a billing account, 1000 free starts a month, then 6 dollars per 1000 |
| **Own film from open survey data and modelling** | aim 9 to 10 | **chosen**: free, ours, may stay online |
| AI video | unreliable | invents stadiums |

**Tested on 23 December 2026 with Dortmund.** Open laser data (18 points per square metre) and an open aerial photograph (25 cm per pixel as loaded) rendered in Blender 5.3 with evening light: 5 to 7 seconds per picture at 1600 x 900. Roofs, solar panels and light look like film. Walls do not: laser data only sees from above, so facades, stands, trusses and trees have to be modelled.

**The film, about 15 seconds** (the user allows longer films; the extra time goes to the ground and the fans)
1. Earth from space, clouds, the sun on the edge of the planet.
2. One unbroken dive through a thin cloud layer to the city at dusk, street lamps coming on.
3. Half a circle around the ground: real roof, real facade, light spilling out.
4. Over the edge of the roof into the bowl: stands full of people, scarves and flags in club colours, floodlight haze.
5. The camera settles behind the halfway line; the official video starts in the same frame.

**Sound:** off at first, a small button for stadium noise from a free recording.

**What each ground is made of**
- Roof and surroundings: laser data and aerial photograph where open (checked: North Rhine-Westphalia, Bavaria photograph). England has open laser data; the service refused our test for now. Italy differs by region; for San Siro nothing free was found yet.
- Everywhere else: footprint and height from Overture Maps, roof and facade modelled from freely licensed photographs.
- Facade, stands, crowd, trees and cars come from shared building blocks, so ground 40 is far quicker than ground 1.

**Steps, each with a gate**
1. Pilot Dortmund, complete film. Gate: the user says it is right. (Style approved on 23 December 2026.)
2. San Siro without laser data. Gate: recognisable at first sight next to a photograph.
3. The famous grounds first and each in full quality, even if one takes long: San Siro, Allianz Arena, Anfield, Old Trafford, Emirates, Olimpico, Tottenham, Maradona, Juventus. Then the rest, rendered at night.
4. The flights and photo tours that are on the site now stay until everything else is done. They are replaced or adapted last.
5. The site plays the film: 1080p for computers, 720p for phones, loaded only after the tap, skippable, a still picture for reduced motion. Target at most 9 MB and 4 MB. The whole site must stay below GitHub's limit of 1 GB.

**State on 23 December 2026, 14:55.** Dortmund: full quality is being computed, 91 of 450 pictures done. Munich: Allianz Arena built from survey heights with every cushion of its skin, flight tested in twelve pictures, queued behind Dortmund. San Siro: built from its mapped plan (three rings, eleven towers, girders, gate roofs), flight tested in twelve pictures, queued behind Munich. No open aerial photograph of Milan exists, so its surroundings are painted from open map data (Overture Maps, OpenStreetMap contributors, ODbL); the same way serves the other cities. Inter needs its own version: blue and black, landing in front of the north stand.

**From good to 10/10, in this order**
1. **Real shape.** Each ground is compared with photographs from the same angle before it is computed. It must be recognised without a caption.
2. **Life.** Fans jump, scarves and flags wave, floodlights glare; no stiff rows, no toy figures.
3. **Camera.** One unbroken move, never through a roof or lamp; every tenth picture of the dive is checked.
4. **Surroundings.** Real streets, houses, trees and street lamps up to the horizon, no visible edge of the map.
5. **Sound.** Stadium noise that swells on the way in, from a free recording, off until tapped.
6. **Handover.** The last picture stays until the official video plays, so there is no black gap.
7. **Second look.** The finished film is watched in full on a phone and a computer; anything below 9 goes back.

**Feedback on the first six seconds of Dortmund (23 December 2026): "I cannot tell where on Earth it goes."** The planet is cut off at the bottom and half in the dark. To fix in every film, before Munich and San Siro are computed:
- Start with the whole globe in the picture, Europe in the middle and in daylight, so that coasts and countries can be read, as in the older flight.
- Thin country borders (Natural Earth, public domain); the destination country lights up, then a point marks the city.
- The camera waits about a second on Europe and dives straight at that point, which stays in the middle all the way down.
- **Only the name of the ground** (user, 23 December 2026): lit letters on the building as in reality, and the name once as text for about three seconds while the ground comes into view. No country and no city. The lit country and the point show the way.
- Day turns to dusk during the dive, hidden by the clouds, so the evening at the ground stays.
- State 23 December, 15:35: built and checked in small test pictures for Dortmund. The film is 1.5 s longer (495 pictures). Pictures 0 to 174 are new; from 175 on every old picture n is picture n + 45 (measured difference 1.9 to 3.4 of 255, from the smaller test size).

**What the user does** (nothing has to be bought or installed; Blender is there and free)
- Computer on mains power, sleep switched off while plugged in, lid open, app open. It sleeps after five minutes at present.
- Optional: own phone clips from grounds (crowd, flags, walk to the seat), filmed by the user.
- Judge each of the first films: faster, slower, brighter, closer to the fans.

**Measures:** no picture without a subject, no visible seams, no melted walls, 30 pictures per second, starts within 1.5 seconds on a normal connection.

**Risks:** modelling time per ground; rendering needs this computer on for several nights; the size of the repository.

## Milestone: the opening show

Wish of 23 December 2026: a very imaginative animation that shows a little of every feature, and a choice of league with striking animations. Starts only when films, goal clips, the Champions League and the better forecast are done.

- **Show:** one connected journey instead of a list of features. Idea to test first: a ball flies through the site; every touch opens a feature (table replay, simulated seasons, player careers, goal clips, stadium flight, live score), all with real data of the day.
- **Choice of league:** each league is a world of its own with its colours, trophy shape drawn by us and its leader; choosing one flies into it and hands over to the league page without a cut.
- **Limits:** skippable at any time, still pictures for reduced motion, first text readable within one second, 60 pictures per second on a mid-range phone, no league or trophy artwork that belongs to others.
- **Gate:** three sketches are shown to the user before one is built.

**Fixed rule for the look.** The plain Apple look stays: much space, few words, calm colours, Inter, the
colour tokens of `web/style.css`, light and dark. From three.js, GSAP, Magic UI, Motion and p5.js the site
takes movement and ideas only, never their own styling. One strong movement per screen; anything playful
that does not explain a number goes.

**Libraries.** GSAP core and ScrollTrigger (standard no-charge licence) and three.js (MIT), self-hosted and
loaded only on the page that uses them. p5.js and Motion bring nothing these two lack, so their code is not
used. A working sketch with real data exists: ball of 10,000 points, title chances, forecast against table,
three leagues as worlds. The user tried it on 23 December 2026 and said
yes, so it is built in now, before the films are finished, and the three sketches of the gate are not needed any more.
It goes on the front page: opening, title chances, forecast against table, choice of league, then the existing shot
films (they stay), then the leagues at a glance. The heading names the real 50,000 simulated seasons; one point stands
for five of them. The heroes of the league pages do not change.

**Libraries for the stadium films** (question of 23 December). The film stays a Blender render: three.js draws live
in the browser like the old flight, which did not look real enough. GSAP may time what lies around the film, the name
of the ground and the soft change to the official video, if that is better than the present CSS.

## Milestone: a front page that is clear at once and impresses

The user (2026-12-24): the start page should be clearer, look less modest, and nobody should have to go back after
choosing a league. Decided:

1. **First screen.** Headline and one sentence, the football of points gathers and parts by itself into one large glowing
   world per competition. No scrolling is needed to choose. A tap flies into the world and opens the competition. The card
   in between and its "Back" button are gone.
2. **Fly into the ground.** One of our finished stadium films fills the screen, with a link to a game there.
3. **Season simulation, then prediction against table.** The two scroll scenes, shorter.
4. **The filmed shots** stay.
5. **All leagues at a glance.** One compact card per competition in a grid, not four long sections.

Apple look, little text, videos stay, what the site is comes first.
