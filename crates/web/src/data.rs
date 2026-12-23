//! Everything the pages read. Loaded once, then never changed.
use crate::fmt::fold;
use crate::i18n::lang;
use model::address::Slugs;
use model::cup::Cup;
use model::glance;
pub use model::glance::Row;
use model::rules::Rules;
use model::site::*;
use model::types::*;
use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

/// Lists by club or player, so that no page searches the whole season for each of its rows.
#[derive(Default)]
pub struct Indexes {
    /// Games in the order of the data, which decides ties in some lists.
    original: HashMap<&'static str, Vec<&'static SiteMatch>>,
    /// Games by matchday and date.
    games: HashMap<&'static str, Vec<&'static SiteMatch>>,
    squads: HashMap<&'static str, Vec<&'static SitePlayer>>,
    scorers: HashMap<&'static str, HashMap<&'static str, &'static SitePlayer>>,
    moves: HashMap<&'static str, Vec<&'static Transfer>>,
    deals: HashMap<&'static str, Vec<&'static Transfer>>,
}

impl Indexes {
    fn new(site: &'static Site) -> Self {
        let mut index = Self::default();
        for game in &site.matches {
            for club in [&game.home, &game.away] {
                index.original.entry(club).or_default().push(game);
            }
        }
        index.games = index.original.clone();
        for games in index.games.values_mut() {
            games.sort_by_key(|m| (m.matchday, &m.date));
        }
        for player in &site.players {
            index.squads.entry(&player.team).or_default().push(player);
            index.scorers.entry(&player.team).or_default().entry(&player.name).or_insert(player);
        }
        for deal in &site.transfers {
            index.deals.entry(&deal.team).or_default().push(deal);
            if let Some(id) = deal.player.as_deref() {
                index.moves.entry(id).or_default().push(deal);
            }
        }
        index
    }

    pub fn original(&self, club: &str) -> &[&'static SiteMatch] {
        self.original.get(club).map_or(&[], Vec::as_slice)
    }
    pub fn games(&self, club: &str) -> &[&'static SiteMatch] {
        self.games.get(club).map_or(&[], Vec::as_slice)
    }
    pub fn squad(&self, club: &str) -> &[&'static SitePlayer] {
        self.squads.get(club).map_or(&[], Vec::as_slice)
    }
    pub fn scorer(&self, club: &str, name: &str) -> Option<&'static SitePlayer> {
        self.scorers.get(club)?.get(name).copied()
    }
    pub fn moves(&self, id: &str) -> &[&'static Transfer] {
        self.moves.get(id).map_or(&[], Vec::as_slice)
    }
    pub fn deals(&self, club: &str) -> &[&'static Transfer] {
        self.deals.get(club).map_or(&[], Vec::as_slice)
    }
}

pub struct Db {
    pub index: Indexes,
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
/// The Champions League. Its pages have no `Db`.
static CUP: OnceLock<Cup> = OnceLock::new();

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

pub fn load_cup(json: &str) -> Result<(), String> {
    CUP.set(serde_json::from_str(json).map_err(|e| e.to_string())?).map_err(|_| "loaded twice".into())
}

pub fn cup() -> Option<&'static Cup> {
    CUP.get()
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
    let index = Indexes::new(site);
    let profiles = site.teams.iter().map(|t| (t.id.as_str(), crate::analysis::profile(&index, &t.id))).collect();
    let tables = (0..=site.forecast.matchday).map(|k| glance::table(site, k)).collect();
    let fresh = DB.set(Db {
        index,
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
    let known = team(id).map(|t| &t.name).or_else(|| at_a_glance(id).map(|p| &p.name)).or_else(|| cup()?.club(id).map(|c| &c.name));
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
    let played = db().index.games(id).iter().take_while(|m| m.matchday <= matchday).filter(|m| m.score.is_some()).count();
    played.checked_sub(1).and_then(|i| perf(id).by_matchday.get(i)).map_or(0., |p| f64::from(p.points) - p.expected_points)
}

/// Games a club still has to play, soonest first.
pub fn remaining(id: &str) -> Vec<&'static SiteMatch> {
    let mut v: Vec<_> = db().index.games(id).iter().copied().filter(|m| m.score.is_none()).collect();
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// The lists by club hold what a search through the whole season finds, in the same order.
    #[test]
    fn indexes_equal_the_plain_search() {
        let mut site = crate::notable::fixture();
        for (i, (h, a, day, date)) in [("A", "B", 3, "2026-09-12"), ("B", "A", 1, "2026-08-23"), ("A", "C", 2, "2026-10-01"), ("C", "A", 2, "2026-08-30"), ("B", "C", 4, "2026-09-20")].into_iter().enumerate() {
            site.matches.push(serde_json::from_value(json!({"id":format!("{i}"),"matchday":day,"date":date,"home":h,"away":a,"score":[1,0],"goals":[]})).unwrap());
        }
        let site: &'static Site = Box::leak(Box::new(site));
        let index = Indexes::new(site);
        let ids = |v: Vec<&SiteMatch>| v.into_iter().map(|m| m.id.clone()).collect::<Vec<_>>();
        for club in ["A", "B", "C", "nobody"] {
            let mut plain: Vec<_> = site.matches.iter().filter(|m| m.home == club || m.away == club).collect();
            assert_eq!(ids(index.original(club).to_vec()), ids(plain.clone()));
            plain.sort_by_key(|m| (m.matchday, &m.date));
            assert_eq!(ids(index.games(club).to_vec()), ids(plain));
            assert_eq!(index.squad(club).len(), site.players.iter().filter(|p| p.team == club).count());
            for p in &site.players {
                let plain = site.players.iter().find(|q| q.team == club && q.name == p.name);
                assert_eq!(index.scorer(club, &p.name).map(|q| &q.id), plain.map(|q| &q.id));
            }
        }
    }
}
