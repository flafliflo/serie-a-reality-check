//! Standalone Champions League updater. The website's league registry stays domestic.
mod clubs;
mod evaluation;
use crate::{Files, Result, abroad, bytes, fetch::Web};
use model::{
    european::{
        CLUBS, Fixture,
        ratings::{Config, Game, Ratings, TUNED},
        table,
        tournament::{Leg, Simulation, simulate},
    },
    fit::day_number,
    forecast::{DRAWS, SEED},
    types::{History, Match, Season, Team},
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

const FOLDER: &str = "data/champions-league";

struct Sources<'a> {
    web: Web,
    cache: Option<&'a Path>,
    entries: Vec<Value>,
}

impl Sources<'_> {
    fn read(&mut self, file: &str, url: String, name: &str, licence: &str) -> Result<Value> {
        let data = match self.cache {
            Some(dir) => fs::read(dir.join(file))?,
            None => {
                let r = (self.web.send)(&url, &vec![])?;
                if r.status != 200 {
                    return Err(format!("{url}: HTTP {}", r.status).into());
                }
                r.body
            }
        };
        let value = serde_json::from_slice(&data)?;
        self.entries.push(json!({"name":name,"url":url,"licence":licence}));
        Ok(value)
    }
}

#[derive(Default)]
struct Dataset {
    index: BTreeMap<String, usize>,
    countries: Vec<usize>,
    associations: BTreeMap<String, usize>,
    games: Vec<Game>,
}

impl Dataset {
    fn club(&mut self, id: &str, league: &str) -> usize {
        let n = self.index.len();
        *self.index.entry(id.into()).or_insert_with(|| {
            let k = self.associations.len();
            self.countries
                .push(*self.associations.entry(league.into()).or_insert(k));
            n
        })
    }
    fn play(&mut self, date: &str, keys: [&str; 2], score: [u8; 2], neutral: bool, season: u16) -> Result<()> {
        let mut club = |key: &str| Ok::<_, String>(self.club(key, clubs::league(key).ok_or_else(|| format!("no league for {key}"))?));
        let clubs = [club(keys[0])?, club(keys[1])?];
        self.games.push(Game { day: day_number(date), clubs, score, neutral, season, round: 0 });
        Ok(())
    }
}

/// Everything but the Champions League since 2025: our three leagues, the stored history of other leagues and the
/// European cups, and this season's foreign leagues.
fn domestic(data: &mut Dataset, sources: &mut Sources, current: bool) -> Result<()> {
    for (rules, league) in model::rules::LEAGUES.into_iter().zip(["it", "en", "de"]) {
        let history: History = crate::load(rules, "history")?;
        for s in history.seasons.iter().filter(|s| s.competition == rules.name) {
            for (date, _, h, a, x, y) in &s.results {
                data.play(date, [&clubs::key(league, h), &clubs::key(league, a)], [*x, *y], false, 0)?;
            }
        }
        let season: Season = crate::load(rules, "season")?;
        for m in season.matches {
            if let Some((x, y)) = m.score() {
                data.play(&m.date, [&clubs::key(league, &m.home), &clubs::key(league, &m.away)], [x, y], false, 0)?;
            }
        }
        for file in ["history", "season"] {
            let path = format!("data/{}/{file}.json", rules.id);
            let licence = match (file, league) {
                ("history", _) => "openfootball, public domain (CC0)",
                (_, "it") => "Wikipedia (CC BY-SA 4.0) and openfootball (CC0)",
                _ => "OpenLigaDB (ODbL 1.0), Wikipedia (CC BY-SA 4.0) and openfootball (CC0)",
            };
            sources.entries.push(json!({"name":rules.name,"url":path,"licence":licence}));
        }
    }
    let history: History = serde_json::from_slice(&fs::read(Path::new(FOLDER).join("history.json"))?)?;
    for s in &history.seasons {
        // European games carry the year their season began.
        let year = if s.competition.ends_with("League") { s.season[..4].parse()? } else { 0 };
        for (date, round, h, a, x, y) in &s.results {
            data.play(date, [h, a], [*x, *y], round == "Final", year)?;
        }
    }
    sources.entries.push(json!({"name":"Earlier seasons abroad and in the European cups","url":format!("{FOLDER}/history.json"),"licence":"openfootball, public domain (CC0)"}));
    if !current {
        return Ok(());
    }
    for league in ["es", "fr", "nl", "pt"] {
        let path = format!("2026-27/{league}.1.json");
        if let Err(e) = foreign(data, sources, league, &path) {
            eprintln!("Skipping {path}: {e}");
        }
    }
    Ok(())
}

/// This season of a league abroad.
fn foreign(data: &mut Dataset, sources: &mut Sources, league: &str, path: &str) -> Result<()> {
    let raw = sources.read(
        &format!("openfootball/{}", path.replace('/', "-")),
        format!("https://raw.githubusercontent.com/openfootball/football.json/master/{path}"),
        path,
        "Public domain (CC0)",
    )?;
    let mut games = vec![];
    for m in raw["matches"].as_array().ok_or("missing domestic matches")? {
        if m["score"]["ft"].is_null() {
            continue;
        }
        let key = |side: &str| -> Result<String> { Ok(clubs::key(league, m[side].as_str().ok_or("missing club")?)) };
        games.push((date(&m["date"])?.to_owned(), key("team1")?, key("team2")?, [goal(&m["score"]["ft"][0])?, goal(&m["score"]["ft"][1])?]));
    }
    // A new spelling would split a club in two. Three clubs come up in a season at most.
    let new: BTreeSet<_> = games.iter().flat_map(|g| [&g.1, &g.2]).filter(|k| !data.index.contains_key(*k)).collect();
    if new.len() > 3 {
        return Err(format!("unknown clubs {new:?}").into());
    }
    for (date, h, a, score) in &games {
        data.play(date, [h, a], *score, false, 0)?;
    }
    Ok(())
}

fn date(v: &Value) -> Result<&str> {
    let d = v.as_str().and_then(|s| s.get(..10)).ok_or("missing date")?;
    if !d.bytes().enumerate().all(|(i, b)| {
        if i == 4 || i == 7 {
            b == b'-'
        } else {
            b.is_ascii_digit()
        }
    }) {
        return Err("invalid date".into());
    }
    Ok(d)
}
fn goal(v: &Value) -> Result<u8> {
    Ok(u8::try_from(v.as_u64().ok_or("missing goals")?)?)
}

fn result(m: &Value, kind: &str) -> Option<(u8, u8)> {
    let r = m["matchResults"]
        .as_array()?
        .iter()
        .find(|r| r["resultTypeKind"] == kind)?;
    Some((goal(&r["pointsTeam1"]).ok()?, goal(&r["pointsTeam2"]).ok()?))
}

fn regulation(m: &Value) -> Result<Option<(u8, u8)>> {
    if m["matchIsFinished"] != true {
        return Ok(None);
    }
    let mut score = result(m, "After90Minutes").ok_or("finished match without regulation result")?;
    // Three January 2026 results were left at 0-0 despite a complete scoring sequence.
    if score == (0, 0) && matches!(m["matchID"].as_u64(), Some(79499 | 79511 | 79512)) {
        let last = m["goals"]
            .as_array()
            .and_then(|g| g.last())
            .ok_or("missing goal sequence")?;
        score = (goal(&last["scoreTeam1"])?, goal(&last["scoreTeam2"])?);
        if abroad::listed(m, score).is_none() {
            return Err("inconsistent scoring sequence".into());
        }
    }
    Ok(Some(score))
}

struct Competition {
    teams: Vec<Team>,
    matches: Vec<Match>,
    fixtures: Vec<Fixture>,
    legs: Vec<Leg>,
    ids: [usize; CLUBS],
}

fn competition(rows: &[Value], data: &mut Dataset, year: u16) -> Result<Competition> {
    let lookup = |v: &Value| -> Result<&clubs::Club> {
        let number = v["teamId"].as_u64().ok_or("missing club number")?;
        clubs::CLUBS
            .iter()
            .find(|c| c.numbers.contains(&number))
            .ok_or_else(|| format!("unknown OpenLigaDB club {number}").into())
    };
    let mut names = BTreeMap::new();
    for m in rows {
        for side in ["team1", "team2"] {
            let c = lookup(&m[side])?;
            names.insert(
                c.id,
                if c.id == "ATH" {
                    "Athletic Club"
                } else {
                    m[side]["teamName"].as_str().ok_or("missing club name")?.trim()
                },
            );
            data.club(c.id, c.league);
        }
    }
    let teams: Vec<_> = names
        .iter()
        .map(|(&id, &name)| Team {
            id: id.into(),
            name: name.into(),
            colors: vec![],
        })
        .collect();
    let ids: Vec<_> = teams.iter().map(|t| data.index[&t.id]).collect();
    let mut out = Competition {
        teams,
        ids: ids.try_into().map_err(|_| "expected 36 clubs")?,
        matches: vec![],
        fixtures: vec![],
        legs: vec![],
    };
    let mut sorted: Vec<_> = rows.iter().collect();
    sorted.sort_by_key(|m| m["matchDateTimeUTC"].as_str());
    let mut previous_legs = BTreeSet::new();
    for m in sorted {
        let group = m["group"]["groupName"].as_str().ok_or("missing group")?;
        let round = if group.contains("Spieltag") {
            0
        } else if group.starts_with("Play") {
            1
        } else if group.starts_with("Achtel") {
            2
        } else if group.starts_with("Viertel") {
            3
        } else if group.starts_with("Halb") {
            4
        } else if group == "Finale" {
            5
        } else {
            return Err(format!("unknown round {group}").into());
        };
        let matchday = if round == 0 {
            m["group"]["groupOrderID"].as_u64().ok_or("missing matchday")? as usize
        } else {
            8 + round
        };
        let [h, a] = [lookup(&m["team1"])?, lookup(&m["team2"])?]
            .map(|c| out.teams.binary_search_by_key(&c.id, |t| t.id.as_str()).unwrap());
        let d = date(&m["matchDateTimeUTC"])?;
        let score = regulation(m)?;
        let bootstrap_day = if round == 0 {
            matchday
        } else {
            let first = previous_legs.insert((round, h.min(a), h.max(a)));
            7 + 2 * round + usize::from(!first)
        };
        if let Some((x, y)) = score {
            data.games.push(Game {
                day: day_number(d),
                clubs: [out.ids[h], out.ids[a]],
                score: [x, y],
                neutral: round == 5,
                season: year,
                round: bootstrap_day,
            });
        }
        if round == 0 {
            out.fixtures.push((h, a, score));
        } else {
            out.legs.push(Leg {
                round: round - 1,
                home: h,
                away: a,
                score,
                extra: result(m, "AfterExtraTime"),
                pens: result(m, "AfterPenalties"),
            });
        }
        out.matches.push(Match {
            id: m["matchID"].as_u64().ok_or("missing match id")?.to_string(),
            matchday,
            date: d.into(),
            home: out.teams[h].id.clone(),
            away: out.teams[a].id.clone(),
            home_goals: score.map(|s| s.0),
            away_goals: score.map(|s| s.1),
            kickoff: m["matchDateTimeUTC"].as_str().map(String::from),
            scorers: score.and_then(|s| abroad::listed(m, s)),
        });
    }
    for c in 0..CLUBS {
        let opponents: BTreeSet<_> = out
            .fixtures
            .iter()
            .filter_map(|&(h, a, _)| {
                if h == c {
                    Some(a)
                } else if a == c {
                    Some(h)
                } else {
                    None
                }
            })
            .collect();
        if out.fixtures.len() != 144
            || opponents.len() != 8
            || opponents.contains(&c)
            || out.fixtures.iter().filter(|f| f.0 == c).count() != 4
        {
            return Err(format!("invalid schedule for {}", out.teams[c].id).into());
        }
    }
    Ok(out)
}

fn forecast(
    data: &Dataset,
    c: &Competition,
    cutoff: i64,
    pre: bool,
) -> Result<(Value, Simulation)> {
    let mut ratings = Ratings::new(&data.countries, TUNED);
    let past = data.games.partition_point(|g| g.day < cutoff);
    for day in data.games[..past].chunk_by(|a, b| a.day == b.day) {
        ratings.observe_day(day);
    }
    let fixtures: Vec<_> = c
        .fixtures
        .iter()
        .map(|&(h, a, s)| (h, a, if pre { None } else { s }))
        .collect();
    let sim = simulate(
        &ratings,
        &c.ids,
        cutoff,
        &fixtures,
        if pre { &[] } else { &c.legs },
        DRAWS,
    )?;
    let prob = |n: u32| f64::from(n) / f64::from(DRAWS);
    let teams: BTreeMap<_, _> = c
        .teams
        .iter()
        .zip(&sim.teams)
        .map(|(t, f)| {
            let p = f.places.map(prob);
            let [r16, qf, sf, final_, win] = f.rounds.map(prob);
            (
                &t.id,
                json!({"expectedPoints":prob(f.points),"positions":p.as_slice(),"top8":prob(f.places[..8].iter().sum()),
          "playoffs":prob(f.places[8..24].iter().sum()),"out":prob(f.places[24..].iter().sum()),
          "roundOf16":r16,"quarterfinal":qf,"semifinal":sf,"final":final_,"winner":win}),
            )
        })
        .collect();
    Ok((json!(teams), sim))
}

pub fn run(cache: Option<&Path>) -> Result<()> {
    let mut data = Dataset::default();
    let mut sources = Sources {
        web: Web::new(),
        cache,
        entries: vec![],
    };
    domestic(&mut data, &mut sources, true)?;
    let mut load = |year| -> Result<Competition> {
        let rows = sources.read(
            &format!("openligadb/ucl-{year}.json"),
            format!("https://api.openligadb.de/getmatchdata/ucl/{year}"),
            &format!("OpenLigaDB {year}"),
            "ODbL 1.0",
        )?;
        competition(rows.as_array().ok_or("expected OpenLigaDB array")?, &mut data, year)
    };
    load(2025)?;
    let c = load(2026)?;
    data.games.sort_by_key(|g| g.day);
    let mut backtest = evaluation::evaluate(&data)?;
    let (pre, _) = forecast(&data, &c, day_number("2026-09-08"), true)?;
    let (now, sim) = forecast(
        &data,
        &c,
        data.games.last().ok_or("no played games")?.day + 1,
        false,
    )?;
    let (rows, order) = table(&c.fixtures);
    let standings: Vec<_> = order
        .iter()
        .map(|&i| {
            let mut r = json!(rows[i]);
            r["club"] = json!(c.teams[i].id);
            r
        })
        .collect();
    let fixtures: Vec<_> = c
        .matches
        .iter()
        .zip(sim.outcomes)
        .filter(|(m, _)| m.score().is_none())
        .map(|(m, p)| {
            let [h, d, a] = p.map(|n| f64::from(n) / f64::from(DRAWS));
            json!({"id":m.id,"pHome":h,"pDraw":d,"pAway":a})
        })
        .collect();
    let mut preseason_order: Vec<_> = c.teams.iter().map(|t| &t.id).collect();
    preseason_order.sort_by(|a, b| {
        pre[b.as_str()]["expectedPoints"]
            .as_f64()
            .unwrap()
            .total_cmp(&pre[a.as_str()]["expectedPoints"].as_f64().unwrap())
    });
    let published = json!({"season":"2026-27","sources":sources.entries,"draws":DRAWS,"seed":SEED,
      "preseason":{"cutoffExclusive":"2026-09-08","table":preseason_order,"teams":pre},"table":standings,"teams":now,"fixtures":fixtures});
    let matches: Vec<_> = c
        .matches
        .iter()
        .map(|m| {
            let mut v = json!(m);
            v["status"] = json!(if m.score().is_some() { "finished" } else { "scheduled" });
            v
        })
        .collect();
    let season = json!({"season":"2026-27","sources":&sources.entries[sources.entries.len()-1..],"teams":c.teams,"matches":matches});
    backtest["sources"] = json!(sources.entries);
    let files = Files(vec![
        ("season", bytes(&season)?),
        ("forecast", bytes(&published)?),
        ("backtest", bytes(&backtest)?),
    ]);
    publish(files, Path::new(FOLDER))
}

/// Tidies up after a run that was cut off. A document that had left the stage goes back to its previous version, so
/// all of them are of one generation again.
fn recover(stage: &Path, dir: &Path) -> Result<()> {
    if !stage.try_exists()? {
        return Ok(());
    }
    for entry in fs::read_dir(stage)? {
        let old = entry?.path();
        let Some(name) = old.file_name().and_then(|n| n.to_str()?.strip_suffix(".previous")) else { continue };
        if !stage.join(name).try_exists()? {
            fs::rename(&old, dir.join(name))?;
        }
    }
    Ok(fs::remove_dir_all(stage)?)
}

/// Stage every document before publishing. Keep the previous generation available
/// for rollback if a destination is locked during the rename sequence.
fn publish(files: Files, dir: &Path) -> Result<()> {
    fs::create_dir_all(dir)?;
    let stage = dir.join(".publishing");
    recover(&stage, dir)?;
    fs::create_dir(&stage).map_err(|e| format!("{}: {e}", stage.display()))?;
    let mut replaced = Vec::new();
    let write = (|| -> Result<()> {
        let names: Vec<_> = files.0.iter().map(|(name, _)| format!("{name}.json")).collect();
        files.save_to(stage.to_str().ok_or("invalid output path")?)?;
        for name in &names {
            let target = dir.join(name);
            if target.try_exists()? {
                fs::copy(&target, stage.join(format!("{name}.previous")))?;
            }
        }
        // Publish the season last, like the domestic updater.
        for name in names
            .iter()
            .filter(|s| s.as_str() != "season.json")
            .chain(names.iter().filter(|s| s.as_str() == "season.json"))
        {
            fs::rename(stage.join(name), dir.join(name))?;
            replaced.push(name.clone());
        }
        Ok(())
    })();
    if write.is_err() {
        for name in replaced.iter().rev() {
            let old = stage.join(format!("{name}.previous"));
            if old.try_exists()? {
                fs::rename(old, dir.join(name))?;
            } else {
                fs::remove_file(dir.join(name))?;
            }
        }
    }
    fs::remove_dir_all(stage)?;
    write
}

#[cfg(test)]
mod tests {
    use super::*;
    use model::european::tournament::path;

    /// Paths of the data are relative to the repository.
    pub fn at_the_root() {
        std::env::set_current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
    }

    #[test]
    fn the_stored_history_has_one_name_for_each_club() {
        at_the_root();
        let mut data = Dataset::default();
        domestic(&mut data, &mut Sources { web: Web::new(), cache: None, entries: vec![] }, false).unwrap();
        assert_eq!(data.games.iter().filter(|g| g.season > 0).count(), 1749);
        assert_eq!(data.games.iter().filter(|g| g.neutral).count(), 12);
        for (key, &i) in &data.index {
            if let Some((league, name)) = key.split_once('/') {
                assert_eq!(&clubs::key(league, name), key);
            }
            assert_eq!(data.associations[clubs::league(key).unwrap()], data.countries[i], "{key}");
        }
        assert_eq!(clubs::key("fr", "Paris Saint-Germain FC"), clubs::key("fr", "Paris Saint-Germain"));
    }

    #[test]
    fn a_run_that_was_cut_off_is_tidied_up() {
        let dir = std::env::temp_dir().join(format!("europe-recover-test-{}", std::process::id()));
        let stage = dir.join(".publishing");
        fs::create_dir_all(&stage).unwrap();
        // The forecast had been replaced, the season not yet.
        for (path, text) in [("forecast.json", "new"), ("season.json", "old"), (".publishing/forecast.json.previous", "old"), (".publishing/season.json", "new"), (".publishing/season.json.previous", "ol")] {
            fs::write(dir.join(path), text).unwrap();
        }
        recover(&stage, &dir).unwrap();
        assert!(!stage.exists());
        for name in ["forecast", "season"] {
            assert_eq!(fs::read_to_string(dir.join(format!("{name}.json"))).unwrap(), "old");
        }
        fs::remove_dir_all(dir).unwrap();
    }

    fn cache(name: &str) -> Option<Vec<Value>> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.europe/openligadb")
            .join(name);
        match fs::read(path) {
            Ok(bytes) => Some(serde_json::from_slice(&bytes).unwrap()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => panic!("{e}"),
        }
    }

    #[test]
    #[cfg(windows)]
    fn locked_destination_rolls_back_all_documents() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = std::env::temp_dir().join(format!("europe-publish-test-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let batch = |v: u8| Files(vec![("forecast", vec![v]), ("backtest", vec![v]), ("season", vec![v])]);
        publish(batch(1), &dir).unwrap();
        let lock = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(dir.join("backtest.json"))
            .unwrap();
        assert!(publish(batch(2), &dir).is_err());
        for name in ["forecast", "backtest", "season"] {
            assert_eq!(fs::read(dir.join(format!("{name}.json"))).unwrap(), [1]);
        }
        drop(lock);
        publish(batch(2), &dir).unwrap();
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn feed_identity_schedule_and_round_totals() {
        let Some(rows) = cache("ucl-2026.json") else { return };
        let mut data = Dataset::default();
        let c = competition(&rows, &mut data, 2026).unwrap();
        assert_eq!(c.fixtures.len(), 144);
        assert_eq!(data.games.len(), 108);
        assert_eq!(c.teams.len(), 36);
        let ids: BTreeSet<_> = clubs::CLUBS.iter().map(|c| c.id).collect();
        assert_eq!(ids.len(), clubs::CLUBS.len());
        for t in &c.teams {
            assert_eq!(t.name, t.name.trim());
        }
        assert_eq!(
            c.matches.iter().map(|m| m.matchday).collect::<BTreeSet<_>>(),
            (1..=8).collect()
        );
        let model = Ratings::new(&data.countries, TUNED);
        let n = 128;
        let sim = simulate(&model, &c.ids, 21000, &c.fixtures, &[], n).unwrap();
        for (i, count) in [16, 8, 4, 2, 1].into_iter().enumerate() {
            assert_eq!(sim.teams.iter().map(|t| t.rounds[i]).sum::<u32>(), n * count);
        }
        for i in 0..36 {
            assert_eq!(sim.teams.iter().map(|t| t.places[i]).sum::<u32>(), n);
        }
        for t in sim.teams {
            assert_eq!(t.places.iter().sum::<u32>(), n);
        }
    }

    #[test]
    fn historical_standings_and_draw_replay() {
        let Some(rows) = cache("ucl-2025.json") else { return };
        let mut data = Dataset::default();
        let c = competition(&rows, &mut data, 2025).unwrap();
        assert_eq!(data.games.len(), 189);
        // Aggregate each club separately from its score lines, then sort the independent table.
        let mut reference: Vec<_> = c
            .teams
            .iter()
            .map(|t| {
                let mut key = [0i16; 6];
                for m in c
                    .matches
                    .iter()
                    .filter(|m| m.matchday <= 8 && (m.home == t.id || m.away == t.id))
                {
                    let (h, a) = m.score().unwrap();
                    let away = m.away == t.id;
                    let (x, y) = if away { (a, h) } else { (h, a) };
                    key[0] += if x > y { 3 } else { i16::from(x == y) };
                    key[1] += i16::from(x) - i16::from(y);
                    key[2] += i16::from(x);
                    key[3] += if away { i16::from(x) } else { 0 };
                    key[4] += i16::from(x > y);
                    key[5] += i16::from(away && x > y);
                }
                (key, t.id.as_str())
            })
            .collect();
        reference.sort_by_key(|&(key, id)| (std::cmp::Reverse(key), id));
        let expected = "ARS FCB LIV TOT BAR CHE SPO MCI RMA INT PSG NEW JUV ATM ATA B04 BVB OLY BRU GAL ASM QAR BOD BEN OM PAP USG PSV ATH NAP CPH AJX SGE SLP VIL KAI";
        let (table, order) = table(&c.fixtures);
        assert_eq!(reference.iter().map(|r| r.1).collect::<Vec<_>>().join(" "), expected);
        for (&i, (key, id)) in order.iter().zip(reference) {
            let r = table[i];
            assert_eq!(c.teams[i].id, id);
            assert_eq!(
                [r.points, r.difference, r.goals, r.away_goals, r.wins, r.away_wins],
                key
            );
        }
        assert_eq!(
            order.map(|i| table[i].points),
            [
                24, 21, 18, 17, 16, 16, 16, 16, 15, 15, 14, 14, 13, 13, 13, 12, 11, 11, 10, 10, 10, 10, 9, 9, 9, 9, 9,
                8, 8, 8, 8, 6, 4, 3, 1, 1
            ]
        );
        let ratings = Ratings::new(&data.countries, TUNED);
        let sim = simulate(&ratings, &c.ids, 21000, &c.fixtures, &c.legs, 20).unwrap();
        // Return legs follow the position in the bracket, not the rank of the club that reached it.
        let path_of = |club| path(order.iter().position(|&i| i == club).unwrap());
        let mut checked = 0;
        for (i, second) in c.legs.iter().enumerate().filter(|(_, l)| l.round == 2 || l.round == 3) {
            if c.legs[..i].iter().any(|l| l.round == second.round && l.home == second.away && l.away == second.home) {
                let [host, guest] = [second.home, second.away].map(path_of);
                assert!(if second.round == 2 { host < guest } else { host == 0 || host == 3 }, "{}", c.teams[second.home].id);
                checked += 1;
            }
        }
        assert_eq!(checked, 6);
        let winner = c.teams.iter().position(|t| t.id == "PSG").unwrap();
        assert_eq!(sim.teams[winner].rounds[4], 20);
    }
}
