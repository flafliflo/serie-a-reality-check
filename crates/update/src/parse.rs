//! Reads fixtures, the result grid and the match boxes of the club articles.
use crate::{Result, clubs::{club_id, in_season}, wikitext::{links, templates, without_notes}};
use model::types::{Scorer, Scorers};
use regex::Regex;
use serde::Serialize;
use serde_json::Value;
use std::{collections::BTreeMap, sync::LazyLock};

const MONTHS: [&str; 12] = ["gennaio", "febbraio", "marzo", "aprile", "maggio", "giugno", "luglio", "agosto", "settembre", "ottobre", "novembre", "dicembre"];

pub type Score = (u8, u8);

macro_rules! pattern {
    ($vis:vis $name:ident, $text:literal) => {
        $vis static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($text).expect("valid pattern"));
    };
}
pub(crate) use pattern;

pattern!(DAY, r"^(\d+)[º°]?\s+([a-z]+)$");
pattern!(ISO, r"^(\d{4})-(\d{2})-(\d{2})$");
pattern!(pub(crate) CELL, r"^(\d+)\s*[-–]\s*(\d+)$");
pattern!(MINUTE, r"^\d+(?:\s*\+\s*\d+)?$");
pattern!(BREAK, r"(?i)<br\s*/?>");
pattern!(NUMBER, r"\d+");

fn is_day(y: u32, month: u32, d: u32) -> bool {
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let days = match month { 2 => 28 + u32::from(leap), 4 | 6 | 9 | 11 => 30, 1..=12 => 31, _ => 0 };
    (1900..2100).contains(&y) && (1..=days).contains(&d)
}

fn is_iso_date(text: &str) -> bool {
    ISO.captures(text).is_some_and(|c| matches!((c[1].parse(), c[2].parse(), c[3].parse()), (Ok(y), Ok(m), Ok(d)) if is_day(y, m, d)))
}

/// ISO date from an Italian day and month such as "23 agosto". None if it is not a real day.
pub fn italian_date(day_month: &str, year: &str) -> Option<String> {
    let lower = day_month.to_lowercase();
    let found = DAY.captures(&lower)?;
    let month = MONTHS.iter().position(|m| *m == &found[2])? as u32 + 1;
    let (y, d) = (year.parse().ok()?, found[1].parse().ok()?);
    is_day(y, month, d).then(|| format!("{y}-{month:02}-{d:02}"))
}

/// Accepts `[2, 1]` and `{"ft": [2, 1]}`. No score yet is fine, a strange one is not.
pub fn score(value: &Value) -> Result<Option<Score>> {
    let value = if value.is_object() { &value["ft"] } else { value };
    if value.is_null() {
        return Ok(None);
    }
    let goals = |i: usize| value[i].as_u64().filter(|g| *g < 100).map(|g| g as u8);
    match (value.as_array().map(Vec::len), goals(0), goals(1)) {
        (Some(2), Some(h), Some(a)) => Ok(Some((h, a))),
        _ => Err(format!("Impossible score {value}").into()),
    }
}

/// Results by match from the table module of the English league article.
pub fn grid(text: &str, warnings: &mut Vec<String>) -> BTreeMap<String, Option<Score>> {
    let text = without_notes(text);
    let mut results = BTreeMap::new();
    for (field, raw) in templates(&text, "#invoke:Sports table").iter().flat_map(|t| &t.fields) {
        let Some(pair) = field.strip_prefix("match_") else { continue };
        let pair = pair.to_uppercase();
        let read = || -> Result<String> {
            let (home, away) = pair.split_once('_').ok_or("not two clubs")?;
            Ok(format!("{}-{}", club_id(home)?, club_id(away)?))
        };
        let id = match read() {
            Ok(id) => id,
            Err(e) => {
                warnings.push(format!("Ignored malformed English grid key {field}: {e}"));
                continue;
            }
        };
        let value = links(raw).first().map_or(raw.as_str(), |l| l.1);
        // A letter stands for a footnote on a match that is still to come.
        let empty = value.is_empty() || value.len() == 1 && value.as_bytes()[0].is_ascii_alphabetic();
        let result = CELL.captures(value).and_then(|c| Some((c[1].parse().ok()?, c[2].parse().ok()?)));
        if result.is_none() && !empty {
            warnings.push(format!("{id}: ignored invalid grid cell '{raw}'"));
        }
        results.insert(id, result);
    }
    results
}

/// Level and title of a heading line.
fn heading(line: &str) -> Option<(usize, &str)> {
    let line = line.trim_end();
    let level = line.len() - line.trim_start_matches('=').len();
    let title = line.trim_matches('=');
    (level >= 2 && line.len() - line.trim_end_matches('=').len() == level && !title.trim().is_empty() && !title.contains('=')).then(|| (level, title.trim()))
}

/// Only the league sections, without cups and friendlies.
fn league_text(text: &str) -> String {
    let (mut active, mut out) = (false, String::new());
    for line in text.split_inclusive('\n') {
        match heading(line) {
            Some((level, title)) if level <= 3 => active = ["serie a", "girone di andata", "girone di ritorno"].contains(&title.to_lowercase().as_str()),
            Some(_) => out.push('\n'),
            None if active => out.push_str(line),
            None => {}
        }
    }
    out
}

/// 45+2 comes after 45 and before 46.
fn clock(minute: &str) -> (u32, u32) {
    let (base, extra) = minute.split_once('+').unwrap_or((minute, "0"));
    (base.parse().unwrap_or(0), extra.parse().unwrap_or(0))
}

fn scorers(raw: &str) -> Vec<Scorer> {
    let mut events = vec![];
    for line in BREAK.split(raw) {
        let people = links(line);
        let [(player, _)] = people[..] else { continue };
        for goal in templates(line, "goal").iter().chain(&templates(line, "gol")) {
            for pair in goal.args.chunks(2) {
                let minute = pair[0].trim_matches(['\'', '′', ' ']);
                if MINUTE.is_match(minute) {
                    let kind = match pair.get(1).unwrap_or(&"").to_lowercase().trim_matches('.') { "rig" => "penalty", "aut" | "a" => "ownGoal", _ => "goal" };
                    events.push(Scorer { player: player.into(), minute: minute.replace(' ', ""), kind: kind.into() });
                }
            }
        }
    }
    events.sort_by(|a, b| (&a.player, clock(&a.minute), &a.kind).cmp(&(&b.player, clock(&b.minute), &b.kind)));
    events
}

/// One match as a club's article tells it.
#[derive(Clone)]
pub struct MatchBox {
    pub id: String,
    pub team: String,
    pub date: Option<String>,
    pub score: Option<Score>,
    pub matchday: Option<usize>,
    pub scorers: Scorers,
}

pub fn match_boxes(text: &str, team: &str, warnings: &mut Vec<String>) -> Vec<MatchBox> {
    let text = league_text(&without_notes(text));
    let read = |f: &crate::wikitext::Template| -> Result<MatchBox> {
        let (home, away) = (club_id(f.get("squadra 1"))?, club_id(f.get("squadra 2"))?);
        if ![home, away].contains(&team) || !in_season(home) || !in_season(away) {
            return Err(format!("unexpected league match {home}-{away}").into());
        }
        let score = match (f.get("punteggio 1"), f.get("punteggio 2")) {
            ("", "") => None,
            (h, a) => Some((h.parse().map_err(|_| format!("bad score '{h}'"))?, a.parse().map_err(|_| format!("bad score '{a}'"))?)),
        };
        let (day, year) = (f.get("giornomese"), f.get("anno"));
        let date = italian_date(day, year);
        if date.is_none() && DAY.is_match(&day.to_lowercase()) && year.parse::<u32>().is_ok() {
            return Err(format!("bad date '{day} {year}'").into());
        }
        Ok(MatchBox {
            id: format!("{home}-{away}"),
            team: team.into(),
            date,
            score,
            matchday: NUMBER.find(f.get("turno")).and_then(|m| m.as_str().parse().ok()),
            scorers: Scorers { home: scorers(f.get("marcatori 1")), away: scorers(f.get("marcatori 2")) },
        })
    };
    templates(&text, "Incontro di club").iter().filter_map(|t| read(t).map_err(|e| warnings.push(format!("{team}: ignored malformed match box ({e})"))).ok()).collect()
}

pub struct Fixture {
    pub id: String,
    pub home: String,
    pub away: String,
    pub round: String,
    pub date: String,
    pub score: Option<Score>,
}

pub fn fixtures(raw: &Value) -> Result<Vec<Fixture>> {
    raw["matches"].as_array().ok_or("a feed without matches")?.iter().map(|m| {
        let text = |k: &str| m[k].as_str().ok_or_else(|| format!("a fixture without {k}"));
        let (home, away, date) = (club_id(text("team1")?)?, club_id(text("team2")?)?, text("date")?);
        if !is_iso_date(date) {
            return Err(format!("bad fixture date '{date}'").into());
        }
        Ok(Fixture { id: format!("{home}-{away}"), home: home.into(), away: away.into(), round: text("round")?.into(), date: date.into(), score: score(&m["score"])? })
    }).collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Match {
    pub id: String,
    pub matchday: usize,
    pub date: String,
    pub original_date: String,
    pub home: String,
    pub away: String,
    pub home_goals: Option<u8>,
    pub away_goals: Option<u8>,
    pub scorers: Option<Scorers>,
    /// Exact start in UTC, once it is fixed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kickoff: Option<String>,
}

/// Settles on one result per match. The score most sources agree on wins.
pub fn combine(f: &Fixture, grid: Option<Score>, boxes: &[MatchBox], warnings: &mut Vec<String>) -> Result<Match> {
    let id = &f.id;
    let day: usize = f.round.strip_prefix("Matchday ").and_then(|d| d.parse().ok()).ok_or_else(|| format!("{id}: bad round '{}'", f.round))?;
    let mut boxes: Vec<&MatchBox> = boxes.iter().collect();
    boxes.sort_by_key(|b| b.team != f.home);
    let by = |team: &str| boxes.iter().rev().find(|b| b.team == team).and_then(|b| b.score);
    let (home, away) = (by(&f.home), by(&f.away));
    let sources = [("English grid", grid), ("openfootball", f.score), (&f.home, home), (&f.away, away)];
    let votes = |s: Score| sources.iter().filter(|v| v.1 == Some(s)).count();
    let agreed = home.filter(|_| home == away);
    let mut result = None;
    for s in [agreed, grid, home, away, f.score].into_iter().flatten() {
        if result.is_none_or(|r| votes(s) > votes(r)) {
            result = Some(s);
        }
    }
    if sources.iter().any(|v| v.1.is_some() && v.1 != result) || result.is_some() && grid.is_none() {
        let list: Vec<String> = sources.iter().map(|(name, s)| format!("{name} {}", s.map_or("none".into(), |(h, a)| format!("{h}-{a}")))).collect();
        warnings.push(format!("{id}: sources differ: {}", list.join(", ")));
    }
    if boxes.len() != 2 || boxes[0].team != f.home || boxes[1].team != f.away {
        let teams: Vec<&str> = boxes.iter().map(|b| b.team.as_str()).collect();
        warnings.push(format!("{id}: match boxes only from [{}]", teams.join(", ")));
    }
    let dated: Vec<&str> = boxes.iter().filter_map(|b| b.date.as_deref()).collect();
    if dated.iter().any(|d| *d != f.date) {
        warnings.push(format!("{id}: dates differ: openfootball {}, Italian {}", f.date, dated.join(", ")));
    }
    if boxes.iter().any(|b| b.matchday.is_some_and(|d| d != day)) {
        warnings.push(format!("{id}: Italian round differs from matchday {day}"));
    }
    let mut selected: Option<&Scorers> = None;
    if let Some((h, a)) = result {
        for b in &boxes {
            if b.score.is_none() {
                warnings.push(format!("{id}: missing Italian score on {}", b.team));
            }
            if b.score != result {
                continue;
            }
            if (b.scorers.home.len(), b.scorers.away.len()) != (h.into(), a.into()) {
                warnings.push(format!("{id}: incomplete scorers on {}", b.team));
            } else if selected.is_none() {
                selected = Some(&b.scorers);
            } else if selected != Some(&b.scorers) {
                warnings.push(format!("{id}: Italian scorer lists disagree"));
            }
        }
    }
    Ok(Match {
        id: id.clone(),
        matchday: day,
        date: dated.first().map_or(&f.date[..], |d| d).into(),
        original_date: f.date.clone(),
        home: f.home.clone(),
        away: f.away.clone(),
        home_goals: result.map(|s| s.0),
        away_goals: result.map(|s| s.1),
        scorers: selected.cloned(),
        kickoff: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_the_grid_and_reports_what_it_cannot_read() {
        let mut w = vec![];
        let g = grid("{{#invoke:Sports table|main|match_ATA_BOL=[[Derby|1–0]]|match_BOL_ATA= |match_INT_MIL=[[Derby|a]]|match_MIL_INT=oops|match_X_ATA=1–0}}", &mut w);
        let expected = [("ATA-BOL", Some((1, 0))), ("BOL-ATA", None), ("INT-MIL", None), ("MIL-INT", None)];
        assert_eq!(g, expected.map(|(k, v)| (k.to_string(), v)).into());
        assert_eq!(w.len(), 2);
    }

    #[test]
    fn feed_scores() {
        for (raw, expected) in [(json!({"ft": [1, 0], "ht": [0, 0]}), Some((1, 0))), (json!([0, 0]), Some((0, 0))), (Value::Null, None)] {
            assert_eq!(score(&raw).unwrap(), expected);
        }
        for raw in [json!([1, -1]), json!([false, 0]), json!([1]), json!("1-0")] {
            assert!(score(&raw).unwrap_err().to_string().starts_with("Impossible score"));
        }
        assert!(fixtures(&json!({"matches": [{"team1": "Made-up FC", "team2": "AS Roma", "round": "Matchday 1", "date": "2026-09-01"}]})).is_err());
    }

    fn fixture(score: Option<Score>) -> Fixture {
        Fixture { id: "ATA-BOL".into(), home: "ATA".into(), away: "BOL".into(), round: "Matchday 1".into(), date: "2026-08-22".into(), score }
    }

    #[test]
    fn only_league_boxes_count() {
        let one = "{{Incontro di club|Squadra 1=Atalanta|Squadra 2=Bologna|Giornomese=23 agosto\n|Anno=2026|Turno=1ª giornata|Punteggio 1=2|Punteggio 2=0\n|Marcatori 1={{Gol|22||41|rig}} [[Mario Rossi|Rossi]]}}";
        let mut w = vec![];
        let boxes = match_boxes(&format!("=== Serie A ===\n{one}{{{{Incontro di club|Sport=calcio}}}}\n=== Coppa Italia ===\n{one}"), "ATA", &mut w);
        assert_eq!((boxes.len(), w.len()), (1, 1));
        let goals = &boxes[0].scorers.home;
        assert_eq!(boxes[0].date.as_deref(), Some("2026-08-23"));
        assert_eq!((goals.len(), &goals[0].minute[..], &goals[1].kind[..]), (2, "22", "penalty"));
        let m = combine(&fixture(Some((0, 2))), Some((1, 0)), &boxes, &mut w).unwrap();
        assert_eq!((m.home_goals, m.away_goals, m.scorers.is_none(), &m.date[..], &m.original_date[..]), (Some(1), Some(0), true, "2026-08-23", "2026-08-22"));
        assert!(w.iter().any(|w| w.contains("sources differ")));
    }

    #[test]
    fn most_sources_win() {
        for (english, italian, feed, winner) in [
            (Some((0, 10)), [(4, 0), (4, 0)], None, (4, 0)),
            (Some((0, 10)), [(4, 0), (4, 0)], Some((0, 10)), (4, 0)),
            (Some((2, 1)), [(0, 0), (2, 1)], Some((0, 0)), (2, 1)),
            (Some((1, 1)), [(0, 0), (2, 1)], Some((3, 0)), (1, 1)),
            (None, [(0, 0), (2, 1)], Some((2, 1)), (2, 1)),
        ] {
            let boxes: Vec<MatchBox> = ["ATA", "BOL"].into_iter().zip(italian).map(|(t, s)| MatchBox { id: "ATA-BOL".into(), team: t.into(), date: None, score: Some(s), matchday: Some(1), scorers: Scorers::default() }).collect();
            let mut w = vec![];
            let m = combine(&fixture(feed), english, &boxes, &mut w).unwrap();
            assert_eq!((m.home_goals.unwrap(), m.away_goals.unwrap()), winner);
            assert!(w.iter().any(|w| w.contains("sources differ")));
        }
    }

    #[test]
    fn dates() {
        assert_eq!(italian_date("1º Febbraio", "2024").as_deref(), Some("2024-02-01"));
        assert_eq!(italian_date("30 febbraio", "2024"), None);
        assert_eq!(italian_date("23 agosto", "0226"), None);
        let feed = |date: &str| fixtures(&json!({"matches": [{"team1": "AS Roma", "team2": "SS Lazio", "round": "Matchday 1", "date": date}]}));
        assert!(feed("2024-02-29").is_ok());
        for date in ["2026-02-29", "2026-13-45", "2026-08-00", "2026-8-1"] {
            assert!(feed(date).is_err(), "{date}");
        }
    }
}
