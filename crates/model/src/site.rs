//! The one document the website loads, trimmed to what it shows.
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize)]
pub struct Site {
    /// Id of the rules in `rules.rs`.
    pub competition: String,
    pub season: String,
    pub updated: String,
    pub teams: Vec<Team>,
    pub matches: Vec<SiteMatch>,
    pub players: Vec<SitePlayer>,
    pub forecast: Forecast,
    pub transfers: Vec<Transfer>,
    pub backtest: Backtest,
    /// Earlier league games between clubs of this season: date, home, away, goals.
    #[serde(default)]
    pub past: Vec<(String, String, String, u8, u8)>,
}

#[derive(Serialize, Deserialize)]
pub struct SiteMatch {
    pub id: String,
    pub matchday: usize,
    pub date: String,
    pub home: String,
    pub away: String,
    pub score: Option<(u8, u8)>,
    /// Chance of a home win, a draw and an away win from earlier results only. Played games have it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<[f64; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video: Option<String>,
    /// Highlights whose owner only lets them play on YouTube itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub watch: Option<String>,
    /// Exact start in UTC, once it is fixed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kickoff: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub figures: crate::live::Figures,
    pub goals: Vec<Goal>,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GoalKind {
    #[serde(rename = "g")]
    Goal,
    #[serde(rename = "p")]
    Penalty,
    #[serde(rename = "o")]
    Own,
}

#[derive(Serialize, Deserialize)]
pub struct Goal {
    /// Counts for the home side.
    pub home: bool,
    pub minute: String,
    pub player: String,
    pub kind: GoalKind,
    /// First and last second of the goal in the video of the game.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clip: Option<(u16, u16)>,
}

#[derive(Serialize, Deserialize)]
pub struct SitePlayer {
    pub id: String,
    pub name: String,
    pub team: String,
    pub position: Option<String>,
    pub left: bool,
    pub apps: Option<u32>,
    pub goals: Option<u32>,
    pub conceded: Option<u32>,
    pub yellow: Option<u32>,
    /// Likely banned for the next league game.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub suspended: bool,
    pub last: Option<LastSeason>,
    pub projection: Projection,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub against: Map<u32>,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TransferKind {
    Permanent,
    Bought,
    Loan,
    LoanOption,
    LoanObligation,
    Free,
    Released,
    Other,
    LoanEnd,
    Promoted,
    Demoted,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub enum Currency {
    #[default]
    EUR,
    GBP,
}

impl Currency {
    pub fn for_league(id: &str) -> Self {
        if id == "premier-league" { Self::GBP } else { Self::EUR }
    }

    fn euro(&self) -> bool { *self == Self::EUR }

    pub fn sign(self) -> &'static str {
        match self { Self::EUR => "€", Self::GBP => "£" }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Transfer {
    pub team: String,
    pub direction: String,
    pub window: String,
    pub position: String,
    pub name: String,
    pub club: Option<String>,
    pub kind: TransferKind,
    #[serde(default, skip_serializing_if = "Currency::euro")]
    pub currency: Currency,
    pub fee: Option<f64>,
    pub player: Option<String>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Career {
    pub born: Option<String>,
    pub clubs: Vec<Spell>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Spell {
    pub years: String,
    pub now: bool,
    pub club: String,
    pub loan: bool,
    pub apps: Option<u32>,
    pub goals: Option<u32>,
    pub conceded: Option<u32>,
}

#[derive(Deserialize, Serialize)]
pub struct Extras {
    pub transfers: Vec<Transfer>,
    pub careers: Map<Career>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Backtest {
    pub evaluation: Map<Evaluation>,
    pub preseason: Map<PreseasonCheck>,
    pub player_check: PlayerCheck,
}

#[derive(Serialize, Deserialize)]
pub struct Evaluation {
    pub matches: u32,
    pub scores: Map<Loss>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Loss {
    pub log_loss: f64,
}

#[derive(Serialize, Deserialize)]
pub struct PreseasonCheck {
    pub dc: Miss,
    pub baseline: Miss,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Miss {
    pub mae_bounds: (f64, f64),
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerCheck {
    pub players: u32,
    pub preseason_better: bool,
}

/// What the front page shows of each competition.
#[derive(Clone, Serialize, Deserialize)]
pub struct Glance {
    pub league: String,
    pub season: String,
    /// When the data last changed: a time in UTC, or only the day of the latest result.
    #[serde(default)]
    pub updated: String,
    pub matchday: usize,
    /// All clubs in the order predicted before the season. The value is their place today.
    pub clubs: Vec<Place>,
    /// First in the real table, with its points.
    pub leader: Place,
    /// Best chance of the title.
    pub favourite: Place,
    /// Furthest ahead of the prediction, in points.
    pub surprise: Place,
    /// Clubs that win at least one simulated season in two hundred, with their chance, best first.
    pub titles: Vec<(String, f64)>,
    /// How many seasons were simulated.
    pub draws: u32,
    /// Right calls and played games with a call, where the competition has them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record: Option<(usize, usize)>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub club_updates: BTreeMap<String, ClubUpdate>,
    pub next: Option<NextGame>,
    /// Latest completed home game per club (date and match slug).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub home_games: BTreeMap<String, (String, String)>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct ClubUpdate {
    pub points: u32,
    pub chance: ClubChance,
    pub probability: f64,
    pub change: Option<f64>,
    pub next: Option<ClubGame>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum ClubChance { Title, TopFour, Relegation }

#[derive(Clone, Serialize, Deserialize)]
pub struct ClubGame {
    pub opponent: String,
    pub slug: String,
    pub date: String,
    pub win: f64,
}

/// What the search knows about a competition. Players and games name a club by its position in `clubs`.
#[derive(Serialize, Deserialize)]
pub struct Index {
    pub league: String,
    pub name: String,
    /// Id, name and address.
    pub clubs: Vec<(String, String, String)>,
    /// Name, club and address.
    pub players: Vec<(String, usize, String)>,
    /// Home, away, date and address.
    pub games: Vec<(usize, usize, String, String)>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Place {
    pub id: String,
    pub name: String,
    pub slug: String,
    pub colors: Vec<String>,
    /// Place, points, chance or difference, depending on where it stands.
    pub value: f64,
}

/// The most promising game of the next matchday. The clubs carry their chance to win.
#[derive(Clone, Serialize, Deserialize)]
pub struct NextGame {
    pub slug: String,
    pub date: String,
    pub home: Place,
    pub away: Place,
    pub draw: f64,
}

pub(crate) fn latest_home_games<'a>(games: impl Iterator<Item = (&'a str, &'a str, &'a str)>) -> BTreeMap<String, (String, String)> {
    let mut latest = BTreeMap::<String, (String, String)>::new();
    for (home, date, slug) in games {
        if latest.get(home).is_none_or(|game| date > game.0.as_str()) {
            latest.insert(home.into(), (date.into(), slug.into()));
        }
    }
    latest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latest_home_game_is_independent_of_fixture_order() {
        let games = [("BVB", "2026-11-07", "november"), ("FCB", "2026-10-03", "munich"), ("BVB", "2026-09-12", "september")];
        let latest = latest_home_games(games.into_iter());
        assert_eq!(latest["BVB"].1, "november");
        assert_eq!(latest["FCB"].1, "munich");
    }
}
