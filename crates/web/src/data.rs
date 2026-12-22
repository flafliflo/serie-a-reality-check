//! Everything the pages read. Loaded once, then never changed.
use crate::fmt::fold;
use model::site::*;
use model::types::*;
use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

pub struct Row {
    pub id: &'static str,
    pub points: u32,
    pub gf: u32,
    pub ga: u32,
}

pub struct Db {
    pub site: &'static Site,
    teams: HashMap<&'static str, &'static Team>,
    players: HashMap<&'static str, &'static SitePlayer>,
    matches: HashMap<&'static str, &'static SiteMatch>,
    fixtures: HashMap<&'static str, &'static Fixture>,
    /// Lower-case, accent-free player names.
    pub folded: HashMap<&'static str, String>,
    /// League table after every matchday; the first entry is before the season.
    tables: Vec<Vec<Row>>,
    pub profiles: BTreeMap<&'static str, crate::analysis::Profile>,
}

static DB: OnceLock<Db> = OnceLock::new();

pub fn db() -> &'static Db {
    DB.get().expect("data is loaded before the first page")
}

pub fn load(json: &str) -> Result<(), String> {
    let site: &'static Site = Box::leak(Box::new(serde_json::from_str(json).map_err(|e| e.to_string())?));
    let folded = site.players.iter().map(|p| (p.id.as_str(), fold(&p.name))).collect();
    let profiles = site.teams.iter().map(|t| (t.id.as_str(), crate::analysis::profile(site, &t.id))).collect();
    let tables = (0..=site.forecast.matchday).map(|k| table_at(site, k)).collect();
    let fresh = DB.set(Db {
        site,
        teams: site.teams.iter().map(|t| (t.id.as_str(), t)).collect(),
        players: site.players.iter().map(|p| (p.id.as_str(), p)).collect(),
        matches: site.matches.iter().map(|m| (m.id.as_str(), m)).collect(),
        fixtures: site.forecast.fixtures.iter().map(|f| (f.id.as_str(), f)).collect(),
        folded,
        tables,
        profiles,
    });
    fresh.map_err(|_| "loaded twice".into())
}

pub fn site() -> &'static Site {
    db().site
}
pub fn rules() -> &'static model::rules::Rules {
    model::rules::by_id(&site().competition).expect("a known competition")
}
pub fn fc() -> &'static Forecast {
    &db().site.forecast
}
pub fn latest() -> usize {
    fc().matchday
}
pub fn team(id: &str) -> Option<&'static Team> {
    db().teams.get(id).copied()
}
/// Name of a club from the data. Unknown ids come back as they are.
pub fn name(id: &str) -> String {
    team(id).map_or_else(|| id.to_string(), |t| t.name.clone())
}
pub fn player(id: &str) -> Option<&'static SitePlayer> {
    db().players.get(id).copied()
}
pub fn game(id: &str) -> Option<&'static SiteMatch> {
    db().matches.get(id).copied()
}
pub fn fixture(id: &str) -> Option<&'static Fixture> {
    db().fixtures.get(id).copied()
}
pub fn perf(id: &str) -> &'static Performance {
    &fc().performance[id]
}
pub fn now(id: &str) -> &'static TeamForecast {
    &fc().current.teams[id]
}
pub fn august(id: &str) -> &'static TeamForecast {
    &fc().preseason.teams[id]
}
pub fn ids() -> impl Iterator<Item = &'static str> {
    site().teams.iter().map(|t| t.id.as_str())
}

/// Order by points, goal difference and goals scored.
fn table_at(site: &'static Site, matchday: usize) -> Vec<Row> {
    let mut rows: Vec<Row> = site.teams.iter().map(|t| Row { id: &t.id, points: 0, gf: 0, ga: 0 }).collect();
    for m in site.matches.iter().filter(|m| m.matchday <= matchday) {
        let Some((x, y)) = m.score else { continue };
        for (id, f, a) in [(&m.home, x, y), (&m.away, y, x)] {
            let r = rows.iter_mut().find(|r| r.id == id).expect("a club of the season");
            r.points += u32::from(model::sim::win_points(f, a));
            r.gf += u32::from(f);
            r.ga += u32::from(a);
        }
    }
    rows.sort_by_key(|r| (std::cmp::Reverse((r.points, r.gf as i32 - r.ga as i32, r.gf)), r.id));
    rows
}

pub fn table(matchday: usize) -> &'static [Row] {
    &db().tables[matchday.min(latest())]
}
pub fn rank_now(id: &str) -> usize {
    table(latest()).iter().position(|r| r.id == id).map_or(0, |i| i + 1)
}

/// Clubs in the order predicted for August.
pub fn predicted_order() -> Vec<&'static str> {
    let mut v: Vec<_> = ids().collect();
    v.sort_by_key(|id| perf(id).preseason_rank);
    v
}

/// Points minus the points predicted for the same games, after a matchday.
pub fn diff_at(id: &str, matchday: usize) -> f64 {
    let played = site().matches.iter().filter(|m| m.matchday <= matchday && m.score.is_some() && (m.home == id || m.away == id)).count();
    played.checked_sub(1).and_then(|i| perf(id).by_matchday.get(i)).map_or(0., |p| f64::from(p.points) - p.expected_points)
}

/// Games a club still has to play, soonest first.
pub fn remaining(id: &str) -> Vec<&'static SiteMatch> {
    let mut v: Vec<_> = site().matches.iter().filter(|m| m.score.is_none() && (m.home == id || m.away == id)).collect();
    v.sort_by_key(|m| (&m.date, m.matchday));
    v
}

/// Games of the next matchday.
pub fn next_round() -> Vec<&'static SiteMatch> {
    let mut v: Vec<_> = site().matches.iter().filter(|m| m.score.is_none()).collect();
    v.sort_by_key(|m| (&m.date, m.matchday, &m.id));
    let round = v.first().map(|m| m.matchday);
    v.retain(|m| Some(m.matchday) == round);
    v
}

pub fn diff(p: &SitePlayer) -> Option<f64> {
    p.projection.rates.as_ref().map(|r| r.diff)
}

/// Players still at their club who have a goal prediction, furthest ahead of it first.
pub fn by_diff() -> Vec<&'static SitePlayer> {
    let mut v: Vec<_> = site().players.iter().filter(|p| !p.left && diff(p).is_some()).collect();
    v.sort_by(|a, b| diff(b).partial_cmp(&diff(a)).expect("a number"));
    v
}
