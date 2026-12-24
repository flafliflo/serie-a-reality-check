//! Builds the files of a league from OpenLigaDB (fixtures, results, scorers), the season articles of its clubs in the
//! English Wikipedia (squads, appearances, scorers) and openfootball (past seasons).
use crate::{Result, english::{self, MatchBox, Person}, fetch::Page, leagues::League, parse::{Match, Score}, season::{Documents, HistoryFile, PastSeason, PlayersFile, Previous, PriorPage, Report, SEASON, SeasonFile, Source, WIKI, quote}, spain, squads::Row};
use model::{fit::day_number, live::Appearances, players::{key, plain}, types::{LastSeason, Scorer, Scorers}};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Appearances per match and club: eleven starters and up to five substitutes.
const PER_MATCH: std::ops::RangeInclusive<u32> = 11..=16;
const ODBL: &str = "ODbL 1.0";

pub struct Inputs {
    /// Answer of OpenLigaDB for this season.
    pub matches: Value,
    /// Past seasons of the league at openfootball: season and content.
    pub past: Vec<(String, Value)>,
    /// Last season of the division below, for the dates of its matches.
    pub below: Option<Value>,
    pub pages: Vec<Page>,
}

/// A match with the clubs it is known by in its source.
struct Tie {
    id: String,
    home: String,
    away: String,
    day: i64,
    score: Option<Score>,
}

fn tie(home: String, away: String, date: &str, score: Option<Score>) -> Tie {
    Tie { id: format!("{home}-{away}"), home, away, day: day_number(date), score }
}

/// The part of a name that is compared when only a surname is written.
fn surname(name: &str) -> String {
    let name = plain(name);
    // "K. Havertz" and "Van Dijk" both keep everything after an initial.
    let rest = name.split_once(". ").map_or(name, |p| p.1);
    key(rest)
}

/// The player that a written name means, if only one fits.
fn resolve<'a>(written: &str, squad: &'a [Person]) -> Option<&'a str> {
    let unique = |test: &dyn Fn(&str) -> bool| {
        let mut hits = squad.iter().map(|p| p.target.as_str()).filter(|t| test(t));
        hits.next().filter(|_| hits.next().is_none())
    };
    let (full, last) = (key(plain(written)), surname(written));
    if last.is_empty() {
        return None;
    }
    let initial = written.split_once(". ").and_then(|p| key(p.0).chars().next());
    unique(&|t| t == written).or_else(|| unique(&|t| key(plain(t)) == full))
        .or_else(|| unique(&|t| key(plain(t)).ends_with(&last) && initial.is_none_or(|i| key(t).starts_with(i))))
        .or_else(|| unique(&|t| key(plain(t)).ends_with(&last)))
        // "Ísak Jóhannesson" for Ísak Bergmann Jóhannesson, "Estêvão Willian" for Estêvão.
        .or_else(|| { let w = key(plain(written).rsplit([' ', '-']).next()?); unique(&|t| w.len() > 3 && key(plain(t)).ends_with(&w)) })
        .or_else(|| { let w = key(plain(written).split(' ').next()?); unique(&|t| w.len() > 3 && key(plain(t)) == w) })
}

/// Replaces written names by article titles. An own goal is scored by a player of the other side.
fn named(s: &Scorers, home: &[Person], away: &[Person]) -> Scorers {
    let side = |list: &[Scorer], own: &[Person], other: &[Person]| list.iter().map(|g| {
        let squad = if g.kind == "ownGoal" { other } else { own };
        Scorer { player: resolve(&g.player, squad).map_or_else(|| g.player.clone(), String::from), ..g.clone() }
    }).collect();
    Scorers { home: side(&s.home, home, away), away: side(&s.away, away, home) }
}

fn fits(s: &Scorers, score: Score) -> bool {
    (s.home.len(), s.away.len()) == (score.0.into(), score.1.into())
}

/// The box of a club's article that tells about a match, by its day.
fn told<'a>(boxes: &'a BTreeMap<String, Vec<MatchBox>>, club: &str, day: i64) -> Option<&'a MatchBox> {
    let list = boxes.get(club)?;
    list.iter().filter(|b| (day_number(&b.date) - day).abs() <= 1).min_by_key(|b| (day_number(&b.date) - day).abs())
}

/// Goals of a finished match as OpenLigaDB lists them, if they add up.
pub(crate) fn listed(m: &Value, score: Score) -> Option<Scorers> {
    let mut goals: Vec<&Value> = m["goals"].as_array()?.iter().collect();
    let total = |g: &Value| Some((g["scoreTeam1"].as_u64()?, g["scoreTeam2"].as_u64()?));
    goals.sort_by_key(|g| total(g).map(|(a, b)| a + b));
    let (mut out, mut before) = (Scorers::default(), (0, 0));
    for g in goals {
        let now = total(g)?;
        let minute = g["matchMinute"].as_u64().filter(|m| *m > 0)?;
        let player = g["goalGetterName"].as_str().map(str::trim).filter(|n| !n.is_empty())?;
        let kind = if g["isOwnGoal"] == true { "ownGoal" } else if g["isPenalty"] == true { "penalty" } else { "goal" };
        let entry = Scorer { player: player.into(), minute: if minute > 90 { format!("90+{}", minute - 90) } else { minute.to_string() }, kind: kind.into() };
        // The running score tells whom the goal counts for, also after an own goal.
        match (now.0.checked_sub(before.0)?, now.1.checked_sub(before.1)?) {
            (1, 0) => out.home.push(entry),
            (0, 1) => out.away.push(entry),
            _ => return None,
        }
        before = now;
    }
    fits(&out, score).then_some(out)
}

/// The result most sources agree on. A single article alone is not enough before the feed has the final score.
fn agreed(feed: Option<Score>, told: [Option<Score>; 2]) -> Option<Score> {
    match (feed, told) {
        (Some(f), [Some(a), Some(b)]) if a == b && a != f => Some(a),
        (None, [Some(a), Some(b)]) if a == b => Some(a),
        (f, _) => f,
    }
}

/// Goals per player of one club, and whether every goal of the club is known.
fn tally(club: &str, squad: &[Person], played: &[(&Tie, Option<Scorers>)]) -> (BTreeMap<String, u32>, bool) {
    let (mut goals, mut complete) = (BTreeMap::new(), true);
    for (t, scorers) in played.iter().filter(|(t, _)| t.score.is_some() && (t.home == club || t.away == club)) {
        let expected = t.score.map_or(0, |s| if t.home == club { s.0 } else { s.1 });
        let Some(list) = scorers.as_ref().map(|s| if t.home == club { &s.home } else { &s.away }) else {
            complete &= expected == 0;
            continue;
        };
        complete &= list.len() == usize::from(expected);
        for g in list.iter().filter(|g| g.kind != "ownGoal") {
            match resolve(&g.player, squad) {
                Some(p) => *goals.entry(p.to_string()).or_default() += 1,
                None => complete = false,
            }
        }
    }
    (goals, complete)
}

/// Appearances counted from line-ups, once nearly all of a club's games have one.
fn counted(club: &str, squad: &[Person], played: &[(&Tie, Option<Scorers>)], lineups: &BTreeMap<String, Appearances>) -> Option<BTreeMap<String, u32>> {
    let games: Vec<&str> = played.iter().filter(|(t, _)| t.score.is_some() && (t.home == club || t.away == club)).map(|p| p.0.id.as_str()).collect();
    let known: Vec<&Vec<String>> = games.iter().filter_map(|id| lineups.get(*id).map(|l| if id.starts_with(&format!("{club}-")) { &l.0 } else { &l.1 })).collect();
    if known.is_empty() || known.len() * 10 < games.len() * 9 {
        return None;
    }
    let mut out = BTreeMap::new();
    for name in known.into_iter().flatten().filter_map(|n| resolve(n, squad)) {
        *out.entry(name.to_string()).or_default() += 1;
    }
    Some(out)
}

/// Whether the appearances of a table can be true after so many matches. An old table shows too few.
fn plausible(squad: &[Person], played: u32) -> bool {
    let apps: u32 = squad.iter().filter_map(|p| p.apps).sum();
    // Tables may lag behind by a match or two.
    played > 0 && apps >= PER_MATCH.start() * played.saturating_sub(2).max(1) && apps <= PER_MATCH.end() * (played + 1)
}

fn row(club: &str, p: &Person, apps: Option<u32>, goals: Option<u32>) -> Row {
    let name = plain(&p.target).split_once(',').map_or(plain(&p.target), |s| s.0).to_string();
    Row { target: Some(p.target.clone()), id: format!("{club}:{}", p.target.replace(' ', "_")), name, team_id: club.into(), position: p.position.map(String::from), left_club: p.left, apps, goals, ..Row::default() }
}

/// A past season at openfootball. Clubs unknown to the league keep their full name.
fn season_of(data: &Value, league: &League) -> Result<Vec<(Tie, String, String)>> {
    let list = data["matches"].as_array().ok_or("openfootball: no matches")?;
    list.iter().map(|m| {
        let text = |k: &str| m[k].as_str().ok_or_else(|| format!("openfootball: no {k}"));
        let club = |k: &str| -> Result<String> { let n = text(k)?; Ok(league.past_id(n).unwrap_or(n).into()) };
        let score = crate::parse::score(&m["score"])?;
        Ok((tie(club("team1")?, club("team2")?, text("date")?, score), text("date")?.into(), text("round")?.into()))
    }).collect()
}

/// Last season's players of every club, read once and then kept.
fn priors(league: &League, inputs: &Inputs, pages: &BTreeMap<&str, &Page>, previous: &Previous, warnings: &mut Vec<String>) -> Result<BTreeMap<String, PriorPage>> {
    let mut out = previous.players.prior_pages.clone();
    let wanted: Vec<_> = league.articles().into_iter().filter(|(id, now, title)| !now && !out.contains_key(*id) && pages.contains_key(title.as_str())).collect();
    if wanted.is_empty() {
        return Ok(out);
    }
    let last = &inputs.past.last().ok_or("no past season")?.1;
    let top = season_of(last, league)?;
    let below = inputs.below.as_ref().map(|b| season_of(b, league)).transpose()?.unwrap_or_default();
    for (club, _, title) in wanted {
        let text = &pages[title.as_str()].text;
        let first = top.iter().any(|t| t.0.home == club);
        let (name, columns, ties) = if first { (league.rules.name, league.columns, &top) } else { (league.below.0, league.below.1, &below) };
        let squad = english::players(text, columns);
        let boxes = BTreeMap::from([(club.to_string(), english::match_boxes(text))]);
        let own: Vec<&Tie> = ties.iter().map(|t| &t.0).filter(|t| t.home == club || t.away == club).collect();
        let games = own.len() as u32;
        let mut covered = 0;
        let mut counted = BTreeMap::<String, u32>::new();
        for b in own.iter().filter_map(|t| told(&boxes, club, t.day)) {
            covered += 1;
            // Only one side has players of this club, so both are searched.
            for g in b.scorers.home.iter().chain(&b.scorers.away).filter(|g| g.kind != "ownGoal") {
                if let Some(p) = resolve(&g.player, &squad) {
                    *counted.entry(p.into()).or_default() += 1;
                }
            }
        }
        let rows: Vec<Row> = if plausible(&squad, games.min(46)) {
            let known = squad.iter().any(|p| p.goals.is_some_and(|g| g > 0));
            let from_boxes = !known && covered * 10 >= games * 9;
            squad.iter().filter(|p| p.apps.is_some()).map(|p| row(club, p, p.apps, if known { p.goals.or(Some(0)) } else if from_boxes { Some(counted.get(&p.target).copied().unwrap_or(0)) } else { None })).collect()
        } else {
            vec![]
        };
        if rows.is_empty() || rows.iter().all(|r| r.goals.is_none()) {
            warnings.push(format!("{title}: no complete table of players ({} read)", squad.len()));
        }
        out.insert(club.into(), PriorPage { competition: name.into(), rows });
    }
    Ok(out)
}

pub fn documents(league: &League, inputs: &Inputs, previous: &Previous, lineups: &BTreeMap<String, Appearances>) -> Result<Documents> {
    let mut warnings = vec![];
    let pages: BTreeMap<&str, &Page> = inputs.pages.iter().map(|p| (p.title.as_str(), p)).collect();
    let wiki = |lang: &str, title: &str| Source { name: title.into(), url: format!("https://{lang}.wikipedia.org/wiki/{}", quote(&title.replace(' ', "_"))), licence: WIKI, revision_timestamp: None };
    let mut sources = match league.feed {
        Some(_) => vec![Source { name: format!("OpenLigaDB {} {SEASON}", league.rules.name), url: "https://www.openligadb.de".into(), licence: ODBL, revision_timestamp: None }],
        None => vec![wiki("en", spain::TABLE), wiki("it", spain::CALENDAR), Source { name: format!("openfootball {} {SEASON}", league.rules.name), url: spain::FIXTURES.into(), licence: "Public domain (CC0)", revision_timestamp: None }],
    };

    let (mut squads, mut boxes) = (BTreeMap::<String, Vec<Person>>::new(), BTreeMap::new());
    for (club, _, title) in league.articles().into_iter().filter(|a| a.1) {
        let Some(page) = pages.get(title.as_str()) else {
            warnings.push(format!("{title}: article missing"));
            continue;
        };
        let mut squad = english::players(&page.text, league.columns);
        if squad.is_empty() && let Some(main) = league.squads.iter().find(|s| s.0 == club).and_then(|s| pages.get(s.1)) {
            squad = english::players(&main.text, league.columns);
        }
        squads.insert(club.into(), squad);
        boxes.insert(club.to_string(), english::match_boxes(&page.text));
        sources.push(Source { name: title.clone(), url: format!("https://en.wikipedia.org/wiki/{}", quote(&title.replace(' ', "_"))), licence: WIKI, revision_timestamp: page.timestamp.clone() });
    }
    let nobody = vec![];
    let squad_of = |club: &str| squads.get(club).unwrap_or(&nobody);

    let list = inputs.matches.as_array().ok_or("OpenLigaDB: not a list")?;
    let club = |m: &Value, side: &str| -> Result<String> {
        let number = m[side]["teamId"].as_u64().ok_or("OpenLigaDB: no club")?;
        Ok(league.clubs.iter().find(|c| c.number == number).ok_or_else(|| format!("OpenLigaDB: unknown club {}", m[side]["teamName"]))?.id.into())
    };
    let mut starts = BTreeMap::<u64, BTreeSet<&str>>::new();
    for m in list {
        starts.entry(m["group"]["groupOrderID"].as_u64().unwrap_or(0)).or_default().insert(m["matchDateTimeUTC"].as_str().unwrap_or(""));
    }
    let (mut matches, mut ties) = (vec![], vec![]);
    for m in list {
        let (home, away) = (club(m, "team1")?, club(m, "team2")?);
        let start = m["matchDateTimeUTC"].as_str().filter(|s| s.len() >= 19).ok_or("OpenLigaDB: no date")?;
        let round = m["group"]["groupOrderID"].as_u64().ok_or("OpenLigaDB: no matchday")?;
        let points = |r: &Value| Some((r["pointsTeam1"].as_u64()?.try_into().ok()?, r["pointsTeam2"].as_u64()?.try_into().ok()?));
        let feed: Option<Score> = m["matchResults"].as_array().filter(|_| m["matchIsFinished"] == true).and_then(|l| points(l.iter().find(|r| r["resultTypeID"] == 2)?));
        let mut t = tie(home, away, &start[..10], None);
        let articles = [&t.home, &t.away].map(|c| told(&boxes, c, t.day));
        t.score = agreed(feed, articles.map(|b| b.map(|b| b.score)));
        if articles.iter().flatten().any(|b| Some(b.score) != feed) {
            warnings.push(format!("{}: sources differ: OpenLigaDB {feed:?}, articles {:?}", t.id, articles.map(|b| b.map(|b| b.score))));
        }
        let scorers = t.score.and_then(|s| {
            let (h, a) = (squad_of(&t.home), squad_of(&t.away));
            let good = articles.into_iter().flatten().find(|b| b.score == s && fits(&b.scorers, s)).map(|b| b.scorers.clone());
            good.or_else(|| listed(m, s)).map(|list| named(&list, h, a))
        });
        if t.score.is_some() && scorers.is_none() {
            warnings.push(format!("{}: scorers unknown", t.id));
        }
        // Until the kick-offs are fixed, a whole matchday has the same one.
        let kickoff = (starts[&round].len() > 1 && &start[11..19] != "00:00:00").then(|| format!("{}Z", &start[..19]));
        matches.push(Match { id: t.id.clone(), matchday: round as usize, date: start[..10].into(), original_date: start[..10].into(), home: t.home.clone(), away: t.away.clone(), home_goals: t.score.map(|s| s.0), away_goals: t.score.map(|s| s.1), scorers: scorers.clone(), kickoff });
        ties.push((t, scorers));
    }
    let known: Vec<(&Tie, Option<Scorers>)> = ties.iter().map(|(t, s)| (t, s.clone())).collect();

    let prior_pages = priors(league, inputs, &pages, previous, &mut warnings)?;
    let mut spells = BTreeMap::<&str, Vec<(&str, u32, u32)>>::new();
    for page in prior_pages.values() {
        for r in &page.rows {
            if let (Some(target), Some(apps), Some(goals)) = (&r.target, r.apps.filter(|a| *a > 0), r.goals) {
                spells.entry(target).or_default().push((&page.competition, apps, goals));
            }
        }
    }

    let best = pages.get(spain::ARTICLE).map(|p| english::top_scorers(&p.text)).unwrap_or_default();
    let (mut players, mut clubs) = (vec![], BTreeMap::new());
    for c in league.clubs {
        let squad = squad_of(c.id);
        let games = ties.iter().filter(|(t, _)| t.score.is_some() && (t.home == c.id || t.away == c.id)).count() as u32;
        let (scorers, complete) = tally(c.id, squad, &known);
        let table = plausible(squad, games);
        let listed = if table { None } else { counted(c.id, squad, &known, lineups) };
        let trusted = table || listed.is_some();
        let mut rows = vec![];
        for p in squad {
            let scored = scorers.get(&p.target).copied().unwrap_or(0).max(if complete { 0 } else { best.get(&p.target).copied().unwrap_or(0) });
            let goals = if complete { Some(scored) } else { p.goals.filter(|_| table).or(Some(scored)) };
            // Players who are only in the squad list have not played.
            let apps = trusted.then(|| listed.as_ref().map_or(p.apps.unwrap_or(0), |l| l.get(&p.target).copied().unwrap_or(0)).max(goals.unwrap_or(0).min(games)));
            let mut r = row(c.id, p, apps, goals);
            let before = spells.get(p.target.as_str()).map_or(&[][..], |s| s);
            // Games of two divisions in one season cannot be added up. The higher one counts.
            let best = before.iter().map(|s| s.0).find(|n| *n == league.rules.name).or(before.first().map(|s| s.0));
            r.last_season = best.map(|n| LastSeason { competition: n.into(), apps: before.iter().filter(|s| s.0 == n).map(|s| s.1).sum(), goals: before.iter().filter(|s| s.0 == n).map(|s| s.2).sum() });
            r.target = None;
            rows.push(r);
        }
        // An article without a table must not erase what was known.
        let old: Vec<Row> = previous.players.players.iter().filter(|p| p.team_id == c.id).cloned().collect();
        if rows.len() < 11 && old.len() >= 11 {
            warnings.push(format!("{}: kept the previous players", c.id));
            rows = old;
        }
        if !trusted {
            warnings.push(format!("{}: no current table of appearances", c.id));
        }
        if !complete {
            warnings.push(format!("{}: not every goal has a known scorer", c.id));
        }
        let sum = |f: fn(&Row) -> Option<u32>| rows.iter().filter_map(f).sum::<u32>();
        clubs.insert(c.id.to_string(), json!({"played": games, "players": rows.len(), "appearances": sum(|r| r.apps), "goals": sum(|r| r.goals), "allGoalsKnown": complete, "appearancesKnown": trusted}));
        players.extend(rows);
    }
    players.sort_by(|a: &Row, b| a.id.cmp(&b.id));
    players.dedup_by(|a, b| a.id == b.id);
    matches.sort_by(|a, b| (a.matchday, &a.id).cmp(&(b.matchday, &b.id)));

    let mut seasons = vec![];
    for (season, data) in &inputs.past {
        let rows = season_of(data, league)?;
        if let Some((t, ..)) = rows.iter().find(|r| [&r.0.home, &r.0.away].iter().any(|c| c.len() > 3)) {
            return Err(format!("openfootball {season}: unknown club in {}", t.id).into());
        }
        let missing = rows.iter().filter(|r| r.0.score.is_none()).count();
        if missing * 20 > rows.len() {
            return Err(format!("openfootball {season}: {missing} of {} results missing", rows.len()).into());
        }
        let mut results: Vec<_> = rows.iter().filter_map(|(t, date, round)| t.score.map(|(h, a)| (date.clone(), round.clone(), t.home.clone(), t.away.clone(), h, a))).collect();
        results.sort();
        sources.push(Source { name: format!("openfootball {} {season}", league.rules.name), url: past_url(season, league.past), licence: "Public domain (CC0)", revision_timestamp: None });
        seasons.push(PastSeason { season: season.clone(), competition: league.rules.name, fixtures: rows.len(), missing_results: missing, results });
    }

    // Checks that stop the update.
    let ids: BTreeSet<&String> = matches.iter().map(|m| &m.id).collect();
    if ids.len() != league.rules.matches() || matches.len() != ids.len() {
        return Err(format!("{}: {} of {} fixtures", league.rules.name, ids.len(), league.rules.matches()).into());
    }
    let played: BTreeSet<&String> = matches.iter().filter(|m| m.home_goals.is_some()).map(|m| &m.id).collect();
    let vanished: Vec<&String> = previous.played.iter().filter(|id| !played.contains(id)).collect();
    if !vanished.is_empty() {
        return Err(format!("Previously played matches vanished: {vanished:?}").into());
    }
    if clubs.values().filter(|c| c["players"].as_u64() < Some(11)).count() > 3 {
        return Err(format!("{}: no players for more than three clubs", league.rules.name).into());
    }
    warnings.sort();
    let totals = json!({"teams": league.clubs.len(), "matches": matches.len(), "played": played.len(), "players": players.len()});
    let teams = league.clubs.iter().map(|c| json!({"id": c.id, "name": c.name, "shortName": c.name, "colors": c.colors})).collect();
    Ok(Documents {
        season: SeasonFile { season: SEASON, sources, teams, matches, generated_at: None },
        players: PlayersFile { players, prior_pages },
        history: HistoryFile { archive: vec![], columns: ["date", "round", "home", "away", "homeGoals", "awayGoals"], seasons },
        validation: Report { totals, warnings, clubs: json!(clubs) },
    })
}

pub fn past_url(season: &str, feed: &str) -> String {
    format!("https://raw.githubusercontent.com/openfootball/football.json/master/{season}/{feed}.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn squad(names: &[&str]) -> Vec<Person> {
        names.iter().map(|n| Person { target: n.to_string(), ..Person::default() }).collect()
    }

    #[test]
    fn written_names_find_one_player() {
        let s = squad(&["Kai Havertz", "Virgil van Dijk", "Gabriel Jesus", "Gabriel Martinelli", "Bruno (footballer, born 1999)", "Jacob Murphy", "Alex Murphy", "Ísak Bergmann Jóhannesson", "Estêvão"]);
        assert_eq!(resolve("K. Havertz", &s), Some("Kai Havertz"));
        assert_eq!(resolve("Van Dijk", &s), Some("Virgil van Dijk"));
        assert_eq!(resolve("J. Murphy", &s), Some("Jacob Murphy"));
        assert_eq!(resolve("Bruno", &s), Some("Bruno (footballer, born 1999)"));
        assert_eq!(resolve("Ísak Jóhannesson", &s), Some("Ísak Bergmann Jóhannesson"));
        assert_eq!(resolve("Estêvão Willian", &s), Some("Estêvão"));
        assert_eq!((resolve("Murphy", &s), resolve("Gabriel", &s), resolve("", &s)), (None, None, None));
    }

    #[test]
    fn goals_follow_the_running_score() {
        let goal = |a: u8, b: u8, minute: u8, own: bool| json!({"scoreTeam1": a, "scoreTeam2": b, "matchMinute": minute, "goalGetterName": "X. Y", "isOwnGoal": own, "isPenalty": false});
        let m = json!({"goals": [goal(1, 1, 92, true), goal(1, 0, 3, false)]});
        let s = listed(&m, (1, 1)).unwrap();
        assert_eq!((s.home[0].minute.as_str(), s.away[0].minute.as_str(), s.away[0].kind.as_str()), ("3", "90+2", "ownGoal"));
        assert!(listed(&m, (2, 1)).is_none());
    }

    #[test]
    fn two_articles_outvote_the_feed_and_one_does_not() {
        assert_eq!(agreed(Some((0, 10)), [Some((4, 0)), Some((4, 0))]), Some((4, 0)));
        assert_eq!(agreed(Some((1, 0)), [Some((4, 0)), None]), Some((1, 0)));
        assert_eq!(agreed(None, [Some((4, 0)), None]), None);
        assert_eq!(agreed(None, [Some((4, 0)), Some((4, 0))]), Some((4, 0)));
    }
}
