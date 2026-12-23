//! Everything the pages read. Loaded once, then never changed.
use crate::fmt::fold;
use crate::i18n::lang;
use model::address::Slugs;
use model::glance;
pub use model::glance::Row;
use model::rules::Rules;
use model::site::*;
use model::types::*;
use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

pub struct Db {
    pub site: &'static Site,
    teams: HashMap<&'static str, &'static Team>,
    players: HashMap<&'static str, &'static SitePlayer>,
    matches: HashMap<&'static str, &'static SiteMatch>,
    fixtures: HashMap<&'static str, &'static Fixture>,
    /// Lower-case, accent-free player names.
    pub folded: HashMap<&'static str, String>,
    /// League table after every matchday; the first entry is before the season.
    tables: Vec<Vec<Row<'static>>>,
    slugs: Slugs,
    rules: &'static Rules,
    pub profiles: BTreeMap<&'static str, crate::analysis::Profile>,
    pub notable: Vec<crate::notable::Finding<'static>>,
}

static DB: OnceLock<Db> = OnceLock::new();
/// What the front page shows. It has no `Db`.
static GLANCES: OnceLock<Vec<Glance>> = OnceLock::new();

pub fn db() -> &'static Db {
    DB.get().expect("data is loaded before the first page")
}

/// Whether the data of one competition is loaded.
pub fn ready() -> bool {
    DB.get().is_some()
}

pub fn slugs() -> Option<&'static Slugs> {
    DB.get().map(|d| &d.slugs)
}

pub fn load_glances(json: &str) -> Result<(), String> {
    GLANCES.set(serde_json::from_str(json).map_err(|e| e.to_string())?).map_err(|_| "loaded twice".into())
}

pub fn glances() -> &'static [Glance] {
    GLANCES.get().map_or(&[], Vec::as_slice)
}

pub fn load(json: &str) -> Result<(), String> {
    let site: &'static Site = Box::leak(Box::new(serde_json::from_str(json).map_err(|e| e.to_string())?));
    let rules = model::rules::by_id(&site.competition).ok_or("an unknown competition")?;
    let folded = site.players.iter().map(|p| (p.id.as_str(), fold(&p.name))).collect();
    let profiles = site.teams.iter().map(|t| (t.id.as_str(), crate::analysis::profile(site, &t.id))).collect();
    let tables = (0..=site.forecast.matchday).map(|k| glance::table(site, k)).collect();
    let fresh = DB.set(Db {
        site,
        teams: site.teams.iter().map(|t| (t.id.as_str(), t)).collect(),
        players: site.players.iter().map(|p| (p.id.as_str(), p)).collect(),
        matches: site.matches.iter().map(|m| (m.id.as_str(), m)).collect(),
        fixtures: site.forecast.fixtures.iter().map(|f| (f.id.as_str(), f)).collect(),
        folded,
        tables,
        slugs: Slugs::new(site),
        rules,
        profiles,
        notable: crate::notable::league(site),
    });
    fresh.map_err(|_| "loaded twice".into())
}

pub fn site() -> &'static Site {
    db().site
}
pub fn rules() -> &'static Rules {
    db().rules
}
pub fn fc() -> &'static Forecast {
    &db().site.forecast
}
pub fn latest() -> usize {
    fc().matchday
}
pub fn team(id: &str) -> Option<&'static Team> {
    DB.get()?.teams.get(id).copied()
}
/// Colours of a club, also on the front page.
pub fn colors(id: &str) -> &'static [String] {
    team(id).map(|t| t.colors.as_slice()).or_else(|| at_a_glance(id).map(|p| p.colors.as_slice())).unwrap_or(&[])
}
/// The club as the front page knows it.
fn at_a_glance(id: &str) -> Option<&'static Place> {
    glances().iter().flat_map(|g| &g.clubs).find(|p| p.id == id)
}
/// Name of a club in the reader's language. Unknown ids come back as they are.
pub fn name(id: &str) -> String {
    let known = team(id).map(|t| &t.name).or_else(|| at_a_glance(id).map(|p| &p.name));
    known.map_or(id, |n| model::text::club(id, n, lang() as usize)).into()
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

pub fn table(matchday: usize) -> &'static [Row<'static>] {
    &db().tables[matchday.min(latest())]
}
pub fn rank_now(id: &str) -> usize {
    table(latest()).iter().position(|r| r.id == id).map_or(0, |i| i + 1)
}

/// Clubs in the order predicted for August.
pub fn predicted_order() -> Vec<&'static str> {
    glance::predicted(site())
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
    glance::next_round(site())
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
