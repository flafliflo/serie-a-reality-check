//! Live scores and match statistics, as the updater writes them and the website reads them.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Home and away value of every known figure, under the short names of the updater.
pub type Figures = BTreeMap<String, (f64, f64)>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Before,
    First,
    Break,
    Second,
    Over,
    /// Postponed, abandoned and the like.
    Off,
}

impl Phase {
    pub fn playing(self) -> bool {
        matches!(self, Phase::First | Phase::Break | Phase::Second)
    }
    pub fn done(self) -> bool {
        matches!(self, Phase::Over | Phase::Off)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LiveGame {
    pub id: String,
    pub kickoff: String,
    pub phase: Phase,
    pub minute: Option<u32>,
    pub score: Option<(u8, u8)>,
    #[serde(default)]
    pub figures: Figures,
    /// How many of the four looks at the statistics have been taken.
    #[serde(default)]
    pub looks: u8,
}

/// The file `live.json` on the branch `live`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Live {
    pub at: String,
    pub games: Vec<LiveGame>,
}

/// Names of everyone who played, home and away.
pub type Appearances = (Vec<String>, Vec<String>);

/// A yellow or red card.
#[derive(Clone, Serialize, Deserialize)]
pub struct Card {
    pub club: String,
    pub player: String,
    pub red: bool,
}

/// The file `statistics.json` of a competition.
#[derive(Default, Serialize, Deserialize)]
pub struct Statistics {
    /// Day of the last look at the fixture list.
    pub listed: String,
    pub kickoffs: BTreeMap<String, String>,
    pub games: BTreeMap<String, Figures>,
    /// Only where no other source lists appearances.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub lineups: BTreeMap<String, Appearances>,
    /// Of the last game of every club.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub cards: BTreeMap<String, Vec<Card>>,
}
