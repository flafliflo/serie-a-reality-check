//! The JSON documents shared by the updater and the website.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type Map<T> = BTreeMap<String, T>;

#[derive(Clone, Serialize, Deserialize)]
pub struct Team {
    pub id: String,
    pub name: String,
    pub colors: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scorer {
    pub player: String,
    pub minute: String,
    pub kind: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Scorers {
    pub home: Vec<Scorer>,
    pub away: Vec<Scorer>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Match {
    pub id: String,
    pub matchday: usize,
    pub date: String,
    pub home: String,
    pub away: String,
    pub home_goals: Option<u8>,
    pub away_goals: Option<u8>,
    #[serde(default)]
    pub scorers: Option<Scorers>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kickoff: Option<String>,
}

impl Match {
    pub fn score(&self) -> Option<(u8, u8)> {
        self.home_goals.zip(self.away_goals)
    }
}

#[derive(Deserialize)]
pub struct Season {
    pub season: String,
    pub teams: Vec<Team>,
    pub matches: Vec<Match>,
}

/// Date, round, home, away, home goals, away goals.
pub type PastResult = (String, String, String, String, u8, u8);

#[derive(Deserialize)]
pub struct PastSeason {
    pub season: String,
    pub competition: String,
    pub results: Vec<PastResult>,
}

/// An older season of the same league from openfootball (CC0). Dates are days since 1970.
#[derive(Clone, Serialize, Deserialize)]
pub struct ArchiveSeason {
    pub year: i32,
    pub games: Vec<(i64, String, String, u8, u8)>,
}

#[derive(Deserialize)]
pub struct History {
    pub seasons: Vec<PastSeason>,
    #[serde(default)]
    pub archive: Vec<ArchiveSeason>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LastSeason {
    pub competition: String,
    pub apps: u32,
    pub goals: u32,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Player {
    pub id: String,
    pub name: String,
    pub team_id: String,
    pub position: Option<String>,
    pub left_club: bool,
    pub apps: Option<u32>,
    pub goals: Option<u32>,
    pub conceded: Option<u32>,
    pub yellow: Option<u32>,
    pub last_season: Option<LastSeason>,
    pub squad_target: Option<String>,
}

#[derive(Deserialize)]
pub struct PriorRow {
    pub target: String,
    pub position: Option<String>,
    pub apps: Option<u32>,
    pub goals: Option<u32>,
}

#[derive(Deserialize)]
pub struct PriorPage {
    pub competition: String,
    pub rows: Vec<PriorRow>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Players {
    pub players: Vec<Player>,
    pub prior_pages: Map<PriorPage>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamForecast {
    pub exp_points: f64,
    pub p10: u32,
    pub p50: u32,
    pub p90: u32,
    pub exp_rank: f64,
    pub positions: Vec<f64>,
    pub title: f64,
    pub top4: f64,
    pub relegation: f64,
}

impl TeamForecast {
    /// Chance of the places 1 to 6, which usually lead to a European cup. The winner of a national cup can shift them.
    pub fn europe(&self) -> f64 {
        self.positions.iter().take(6).sum::<f64>().min(1.)
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Odds {
    pub exp_points: f64,
    pub title: f64,
    pub top4: f64,
    pub relegation: f64,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub matchday: usize,
    pub teams: Map<Odds>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PathPoint {
    pub matchday: usize,
    pub points: u32,
    pub expected_points: f64,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Performance {
    pub played: usize,
    pub points: u32,
    pub expected_points: f64,
    pub diff: f64,
    pub tail_probability: f64,
    pub preseason_rank: usize,
    pub current_rank: usize,
    pub by_matchday: Vec<PathPoint>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pair {
    pub p_home: f64,
    pub p_draw: f64,
    pub p_away: f64,
    pub exp_home: f64,
    pub exp_away: f64,
    pub cs_home: f64,
    pub cs_away: f64,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fixture {
    pub id: String,
    pub p_home: f64,
    pub p_draw: f64,
    pub p_away: f64,
    pub exp_home: f64,
    pub exp_away: f64,
    /// Home goals, away goals, probability.
    pub top_scores: Vec<(u8, u8, f64)>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Preseason {
    pub reconstructed: bool,
    pub cutoff: String,
    pub teams: Map<TeamForecast>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Current {
    pub teams: Map<TeamForecast>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Forecast {
    pub season: String,
    pub based_on_matches: usize,
    pub matchday: usize,
    pub draws: u32,
    pub model_version: String,
    pub preseason: Preseason,
    pub current: Current,
    pub snapshots: Vec<Snapshot>,
    pub performance: Map<Performance>,
    pub fixtures: Vec<Fixture>,
    pub matchups: Map<Map<Pair>>,
    /// What the browser needs to play the season out itself.
    pub posterior: crate::fit::Posterior,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Confidence {
    High,
    Medium,
    Low,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rates {
    pub preseason_rate: f64,
    pub current_rate: f64,
    pub rate_low: f64,
    pub rate_high: f64,
    pub shape: f64,
    pub expected_goals: f64,
    pub diff: f64,
    pub tail_probability: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lower_tail_probability: Option<f64>,
    /// Goals and appearances at up to two previous clubs of a signing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub earlier_record: Option<(u32, u32)>,
    pub team_mean_lambda: f64,
}

/// Either scoring rates, a goalkeeper (basis only) or a reason why there are none.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Projection {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unavailable: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub basis: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<Confidence>,
    #[serde(default, flatten, skip_serializing_if = "Option::is_none")]
    pub rates: Option<Rates>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct PositionPrior {
    pub mean: f64,
    pub strength: f64,
    pub players: usize,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Projections {
    pub players: Map<Projection>,
    pub head_to_head: Map<Map<u32>>,
    pub unmatched_scorers: Vec<Unmatched>,
    pub position_priors: Map<PositionPrior>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Unmatched {
    #[serde(rename = "match")]
    pub id: String,
    pub team: String,
    pub player: String,
    pub minute: String,
}
