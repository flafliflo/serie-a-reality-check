//! Turns the source pages into the season's data files, and checks them before anything is replaced.
use crate::{Result, clubs::{CLUBS, current_pages, prior_pages}, fetch::Inputs, parse::{Match, combine, fixtures, grid, match_boxes}, squads::{self, Row}};
use model::types::LastSeason;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub const SEASON: &str = "2026-27";
pub const WIKI: &str = "CC BY-SA 4.0";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    pub name: String,
    pub url: String,
    pub licence: &'static str,
    pub revision_timestamp: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeasonFile {
    pub season: &'static str,
    pub sources: Vec<Source>,
    pub teams: Vec<Value>,
    pub matches: Vec<Match>,
    pub generated_at: Option<String>,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct PriorPage {
    pub competition: String,
    pub rows: Vec<Row>,
}

#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PlayersFile {
    pub players: Vec<Row>,
    pub prior_pages: BTreeMap<String, PriorPage>,
}

#[derive(Serialize)]
pub struct HistoryFile {
    pub archive: Vec<model::types::ArchiveSeason>,
    pub columns: [&'static str; 6],
    pub seasons: Vec<PastSeason>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PastSeason {
    pub season: String,
    pub competition: &'static str,
    pub fixtures: usize,
    pub missing_results: usize,
    pub results: Vec<(String, String, String, String, u8, u8)>,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClubCheck {
    played: u32,
    wins: u32,
    draws: u32,
    losses: u32,
    points: u32,
    gf: u32,
    ga: u32,
    players: usize,
    with_appearance: usize,
    appearances: u32,
    player_goals: u32,
    gk_conceded: u32,
    unknown_position: usize,
    missing_stats: usize,
    goal_difference_unattributed: i64,
    appearances_in_range: bool,
}

#[derive(Serialize)]
pub struct Report {
    pub totals: Value,
    pub warnings: Vec<String>,
    pub clubs: Value,
}

pub struct Documents {
    pub season: SeasonFile,
    pub players: PlayersFile,
    pub history: HistoryFile,
    pub validation: Report,
}

/// The files of the previous update: players to fall back on and matches that must not vanish.
#[derive(Default)]
pub struct Previous {
    pub players: PlayersFile,
    pub played: BTreeSet<String>,
}

/// Percent-encoding for a path. Letters, digits and `_.-~/` stay.
pub fn quote(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() || b"_.-~/".contains(&b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect()
}

pub fn documents(inputs: &Inputs, previous: &Previous) -> Result<Documents> {
    let (mut warnings, mut sources, mut players, mut priors) = (vec![], vec![], Vec::<Row>::new(), BTreeMap::new());
    let mut boxes = BTreeMap::<String, Vec<_>>::new();
    let mut failed = BTreeSet::new();
    let current = current_pages();
    let expected: BTreeMap<String, (&str, bool)> = prior_pages().into_iter().map(|(id, t)| (t, (id, false))).chain(current.into_iter().map(|(id, t)| (t, (id, true)))).collect();
    let pages: BTreeMap<&str, _> = inputs.pages.iter().map(|p| (p.title.as_str(), p)).collect();
    if inputs.pages.len() != expected.len() || !pages.keys().all(|t| expected.contains_key(*t)) {
        return Err("Missing, duplicate or unexpected Italian club page".into());
    }
    for (title, page) in pages {
        let (team, now) = expected[title];
        let saved = previous.players.prior_pages.get(team);
        let read = squads::rows(&page.text, team, now, &mut warnings).and_then(|(competition, rows)| {
            if now && (competition != "Serie A" || rows.iter().all(|r| r.apps.is_none())) {
                Err("missing Serie A statistics".into())
            } else if !now && rows.is_empty() && saved.is_some_and(|s| !s.rows.is_empty()) {
                Err("previously populated prior-season table is empty".into())
            } else {
                Ok(PriorPage { competition, rows })
            }
        });
        // One broken article must not hold up the other clubs. Its last good rows stay.
        let table = read.or_else(|e| {
            failed.insert(team);
            if failed.len() > 3 {
                return Err(format!("Player tables failed for more than three clubs, last {title}: {e}"));
            }
            let old: Vec<Row> = previous.players.players.iter().filter(|p| p.team_id == team).cloned().collect();
            let kept = if now { (!old.is_empty()).then(|| PriorPage { competition: "Serie A".into(), rows: old }) } else { saved.cloned() };
            let kept = kept.ok_or_else(|| format!("{title}: no prior player data for fallback ({e})"))?;
            warnings.push(format!("{title}: retained previous player records ({e})"));
            Ok(kept)
        })?;
        sources.push(Source { name: title.into(), url: format!("https://it.wikipedia.org/wiki/{}", quote(&title.replace(' ', "_"))), licence: WIKI, revision_timestamp: page.timestamp.clone() });
        if now {
            players.extend(table.rows);
            for b in match_boxes(&page.text, team, &mut warnings) {
                boxes.entry(b.id.clone()).or_default().push(b);
            }
        } else {
            if table.rows.len() < 18 {
                warnings.push(format!("{title}: only {} prior-season player records", table.rows.len()));
            }
            priors.insert(team.to_string(), table);
        }
    }

    let mut spells = BTreeMap::<&str, Vec<(&str, u32, u32)>>::new();
    for page in priors.values() {
        for row in &page.rows {
            if let (Some(target), Some(apps)) = (&row.target, row.apps) {
                spells.entry(target).or_default().push((page.competition.trim_end_matches("+play-off"), apps, row.goals.unwrap_or(0)));
            }
        }
    }
    for p in &mut players {
        // A retained record has no target any more. It already contains its last season.
        let Some(target) = p.target.take() else { continue };
        let all = spells.get(&target[..]).map_or(&[][..], |s| s);
        let active: Vec<_> = all.iter().filter(|s| s.1 > 0 || all.iter().all(|s| s.1 == 0)).collect();
        let leagues: BTreeSet<&str> = active.iter().map(|s| s.0).collect();
        match leagues.len() {
            0 => {}
            1 => p.last_season = Some(LastSeason { competition: active[0].0.into(), apps: active.iter().map(|s| s.1).sum(), goals: active.iter().map(|s| s.2).sum() }),
            _ => warnings.push(format!("{}: prior appearances in multiple competitions", p.id)),
        }
    }

    let league = &inputs.league;
    sources.push(Source { name: league.title.clone(), url: format!("https://en.wikipedia.org/?oldid={}", league.revision), licence: WIKI, revision_timestamp: league.timestamp.clone() });
    let scores = grid(&league.text, &mut warnings);
    let (mut matches, mut seasons) = (vec![], vec![]);
    for feed in &inputs.feeds {
        let mut rows = fixtures(&feed.data)?;
        let competition = if feed.tier == 1 { "Serie A" } else { "Serie B" };
        sources.push(Source { name: format!("openfootball {competition} {}", feed.season), url: feed.url.clone(), licence: "Public domain (CC0)", revision_timestamp: None });
        if feed.season == SEASON && feed.tier == 1 {
            let ids: BTreeSet<&String> = rows.iter().map(|r| &r.id).collect();
            if scores.is_empty() || !scores.keys().chain(boxes.keys()).all(|id| ids.contains(id)) {
                return Err("Grid, Italian boxes or fixtures contain inconsistent match identities".into());
            }
            warnings.extend(ids.iter().filter(|id| !scores.contains_key(**id)).map(|id| format!("{id}: missing English grid cell")));
            for r in &rows {
                matches.push(combine(r, scores.get(&r.id).copied().flatten(), boxes.get(&r.id).map_or(&[], |b| b), &mut warnings)?);
            }
            continue;
        }
        let missing: Vec<&str> = rows.iter().filter(|r| r.score.is_none()).map(|r| r.id.as_str()).collect();
        if !missing.is_empty() {
            warnings.push(format!("{} {competition}: {} fixtures missing results: {}", feed.season, missing.len(), missing.join(", ")));
        }
        let (total, missing) = (rows.len(), missing.len());
        rows.sort_by(|a, b| (&a.date, &a.id).cmp(&(&b.date, &b.id)));
        let results = rows.into_iter().filter_map(|r| r.score.map(|(h, a)| (r.date, r.round, r.home, r.away, h, a))).collect();
        seasons.push(PastSeason { season: feed.season.clone(), competition, fixtures: total, missing_results: missing, results });
    }
    players.sort_by(|a, b| a.id.cmp(&b.id));
    matches.sort_by(|a, b| (a.matchday, &a.id).cmp(&(b.matchday, &b.id)));
    let validation = validate(&matches, &players, previous, warnings)?;
    let teams = CLUBS.iter().map(|c| json!({"id": c.id, "name": c.name, "shortName": c.name, "colors": c.colors})).collect();
    Ok(Documents {
        season: SeasonFile { season: SEASON, sources, teams, matches, generated_at: None },
        players: PlayersFile { players, prior_pages: priors },
        history: HistoryFile { archive: vec![], columns: ["date", "round", "home", "away", "homeGoals", "awayGoals"], seasons },
        validation,
    })
}

fn validate(matches: &[Match], players: &[Row], previous: &Previous, mut warnings: Vec<String>) -> Result<Report> {
    let pairs: BTreeSet<String> = CLUBS.iter().flat_map(|h| CLUBS.iter().filter(|a| a.id != h.id).map(|a| format!("{}-{}", h.id, a.id))).collect();
    if matches.len() != pairs.len() || matches.iter().any(|m| !pairs.contains(&m.id)) || matches.iter().map(|m| &m.id).collect::<BTreeSet<_>>().len() != pairs.len() {
        return Err("Incomplete or duplicate double round-robin fixture list".into());
    }
    if players.iter().map(|p| &p.id).collect::<BTreeSet<_>>().len() != players.len() {
        return Err("Duplicate player ID".into());
    }
    let played: BTreeSet<&String> = matches.iter().filter(|m| m.home_goals.is_some()).map(|m| &m.id).collect();
    let vanished: Vec<&String> = previous.played.iter().filter(|id| !played.contains(id)).collect();
    if !vanished.is_empty() {
        return Err(format!("Previously played matches vanished: {vanished:?}").into());
    }
    let mut clubs = BTreeMap::new();
    for club in CLUBS.iter().map(|c| c.id) {
        let mut t = ClubCheck::default();
        for m in matches {
            let (Some(h), Some(a)) = (m.home_goals, m.away_goals) else { continue };
            let (f, g) = if m.home == club { (h, a) } else if m.away == club { (a, h) } else { continue };
            t.played += 1;
            t.gf += u32::from(f);
            t.ga += u32::from(g);
            t.points += u32::from(model::sim::win_points(f, g));
            *match f.cmp(&g) { std::cmp::Ordering::Greater => &mut t.wins, std::cmp::Ordering::Equal => &mut t.draws, std::cmp::Ordering::Less => &mut t.losses } += 1;
        }
        let rows: Vec<&Row> = players.iter().filter(|p| p.team_id == club).collect();
        if rows.iter().all(|p| p.apps.is_none()) {
            return Err(format!("{club}: no player statistics").into());
        }
        let sum = |f: fn(&Row) -> Option<u32>| rows.iter().filter_map(|r| f(r)).sum::<u32>();
        t.players = rows.len();
        t.with_appearance = rows.iter().filter(|p| p.apps.is_some_and(|a| a > 0)).count();
        (t.appearances, t.player_goals, t.gk_conceded) = (sum(|r| r.apps), sum(|r| r.goals), sum(|r| r.conceded));
        t.unknown_position = rows.iter().filter(|p| p.position.is_none()).count();
        t.missing_stats = rows.iter().filter(|p| p.apps.is_none()).count();
        t.goal_difference_unattributed = i64::from(t.gf) - i64::from(t.player_goals);
        t.appearances_in_range = (11 * t.played..=16 * t.played).contains(&t.appearances);
        if t.goal_difference_unattributed != 0 {
            let note = if t.goal_difference_unattributed > 0 { "possible own goals or incomplete player data" } else { "player total exceeds GF" };
            warnings.push(format!("{club}: GF minus recorded player goals = {} ({note})", t.goal_difference_unattributed));
        }
        if !t.appearances_in_range {
            warnings.push(format!("{club}: appearances outside 11–16 per played match"));
        }
        if t.ga != t.gk_conceded {
            warnings.push(format!("{club}: GA {}, recorded GK conceded {}", t.ga, t.gk_conceded));
        }
        if t.unknown_position + t.missing_stats > 0 {
            warnings.push(format!("{club}: {} unknown positions, {} squad players without statistics", t.unknown_position, t.missing_stats));
        }
        clubs.insert(club, t);
    }
    warnings.sort();
    Ok(Report { totals: json!({"teams": CLUBS.len(), "matches": matches.len(), "played": played.len(), "players": players.len()}), warnings, clubs: serde_json::to_value(clubs)? })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{fetch::{Feed, League, Page}, squads::tests::TABLE};

    fn inputs() -> Inputs {
        let page = |title: String, text: String| Page { title, timestamp: Some("2026-12-20T00:00:00Z".into()), text };
        let mut pages: Vec<Page> = CLUBS.iter().zip(current_pages()).map(|(c, (_, t))| page(t, TABLE.replace("Nicolás González", c.name))).collect();
        pages.extend(prior_pages().into_iter().map(|(_, t)| page(t, TABLE.replace("Serie A", "Serie B"))));
        let pairs: Vec<(&str, &str)> = CLUBS.iter().flat_map(|h| CLUBS.iter().filter(|a| a.id != h.id).map(|a| (h.id, a.id))).collect();
        let cells: String = pairs.iter().enumerate().map(|(i, (h, a))| format!("|match_{h}_{a}={}", if i == 0 { "2–0" } else { "" })).collect();
        let matches: Vec<Value> = pairs.iter().enumerate().map(|(i, (h, a))| json!({"team1": h, "team2": a, "round": format!("Matchday {}", 1 + i / 10), "date": "2026-08-23"})).collect();
        Inputs {
            pages,
            league: League { title: "League".into(), revision: 1, timestamp: None, text: format!("{{{{#invoke:Sports table|main{cells}}}}}") },
            feeds: vec![Feed { season: SEASON.into(), tier: 1, url: String::new(), data: json!({"matches": matches}) }],
        }
    }

    fn page<'a>(inputs: &'a mut Inputs, title: &str) -> &'a mut String {
        &mut inputs.pages.iter_mut().find(|p| p.title == title).expect("known page").text
    }

    fn message(r: Result<Documents>) -> String {
        r.err().expect("an error").to_string()
    }

    #[test]
    fn played_matches_and_club_pages_must_not_vanish() {
        let mut i = inputs();
        let first = documents(&i, &Previous::default()).unwrap();
        assert_eq!(first.season.matches.iter().filter(|m| m.home_goals.is_some()).count(), 1);
        let previous = Previous { players: first.players, played: ["ATA-BOL".to_string()].into() };
        i.league.text = i.league.text.replace("2–0", "");
        assert!(message(documents(&i, &previous)).contains("vanished"));
        i.pages.pop();
        assert!(message(documents(&i, &previous)).contains("club page"));
    }

    #[test]
    fn last_season_follows_a_transfer() {
        let mut i = inputs();
        *page(&mut i, "Atalanta Bergamasca Calcio 2025-2026") = TABLE.replace("Serie A", "Serie B").replace("Nicolás González", "Transfer Player");
        *page(&mut i, "Bologna Football Club 1909 2026-2027") = TABLE.replace("Nicolás González", "Transfer Player");
        let d = documents(&i, &Previous::default()).unwrap();
        let p = d.players.players.iter().find(|p| p.name == "Transfer Player").unwrap();
        assert_eq!((&p.team_id[..], &p.last_season), ("BOL", &Some(LastSeason { competition: "Serie B".into(), apps: 4, goals: 1 })));
    }

    #[test]
    fn a_broken_article_keeps_its_last_good_rows() {
        let mut i = inputs();
        let good = documents(&i, &Previous::default()).unwrap().players;
        for title in ["Atalanta Bergamasca Calcio 2026-2027", "Bologna Football Club 1909 2025-2026"] {
            *page(&mut i, title) = "{{broken".into();
        }
        assert!(message(documents(&i, &Previous::default())).contains("no prior player data"));
        let previous = Previous { players: good.clone(), played: BTreeSet::new() };
        let recovered = documents(&i, &previous).unwrap();
        assert_eq!(recovered.players, good);
        assert_eq!(recovered.validation.warnings.iter().filter(|w| w.contains("retained previous")).count(), 2);
        for title in ["Como 1907 2026-2027", "Football Club Internazionale Milano 2026-2027"] {
            *page(&mut i, title) = "{{broken".into();
        }
        assert!(message(documents(&i, &previous)).contains("three clubs"));
    }

    #[test]
    fn links_are_encoded() {
        assert_eq!(quote("Società_Sportiva_Lazio"), "Societ%C3%A0_Sportiva_Lazio");
    }
}
