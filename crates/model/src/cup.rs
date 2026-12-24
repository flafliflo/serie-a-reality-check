//! The Champions League as the website reads it: clubs in the order of the table, games and chances.
use crate::address::slug;
use crate::site::{Glance, Goal, NextGame, Place};
use serde::{Deserialize, Serialize};

pub const ID: &str = "champions-league";
pub const NAME: &str = "Champions League";
/// Whether the site shows it. Off while clubs still miss their crest.
pub const SHOWN: bool = true;
/// The first eight skip the play-offs, places 9 to 24 play them, the others are out.
pub const DIRECT: usize = 8;
pub const ALIVE: usize = 24;
/// Matchdays of the league phase. Later numbers are the play-offs, the round of 16 and so on.
pub const PHASE: usize = 8;
/// How many clubs reach each stage of `Chances::stages`.
pub const STAGES: [usize; 6] = [ALIVE, 16, 8, 4, 2, 1];

#[derive(Clone, Serialize, Deserialize)]
pub struct Chances {
    /// Points expected after the league phase.
    pub points: f64,
    pub direct: f64,
    /// Play-offs or better, round of 16, quarter-finals, semi-finals, final, title.
    pub stages: [f64; 6],
}

impl Chances {
    pub fn title(&self) -> f64 {
        self.stages[5]
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Club {
    pub id: String,
    /// The German name; `text::club` knows the others.
    pub name: String,
    pub slug: String,
    /// Competition and address of the club where this site has its league.
    pub home: Option<(String, String)>,
    pub played: u32,
    pub points: u32,
    pub goals: u32,
    pub against: u32,
    pub before: Chances,
    pub now: Chances,
}

#[derive(Serialize, Deserialize)]
pub struct Game {
    pub id: String,
    pub slug: String,
    pub matchday: usize,
    pub date: String,
    pub home: String,
    pub away: String,
    pub score: Option<(u8, u8)>,
    /// Home win, draw, away win.
    pub chance: Option<[f64; 3]>,
    pub goals: Vec<Goal>,
    /// Official highlights that play on this site.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video: Option<String>,
    /// Official highlights that only play on YouTube itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub watch: Option<String>,
}

/// How far the model was off in one season (log loss), next to simpler ways.
#[derive(Serialize, Deserialize)]
pub struct Trial {
    pub season: String,
    pub games: usize,
    pub model: f64,
    pub elo: f64,
    pub base: f64,
}

#[derive(Serialize, Deserialize)]
pub struct Cup {
    pub season: String,
    /// Day of the latest result.
    pub updated: String,
    pub draws: u32,
    /// In the order of the table.
    pub clubs: Vec<Club>,
    pub games: Vec<Game>,
    pub trials: Vec<Trial>,
}

/// Names from the source that no fan would use.
const NAMES: [(&str, &str); 23] = [
    ("AEK", "AEK Athen"), ("ATM", "Atlético Madrid"), ("BAR", "Barcelona"), ("BET", "Betis Sevilla"), ("BOD", "Bodø/Glimt"), ("BRU", "Brügge"),
    ("FCP", "Porto"), ("FEN", "Fenerbahçe"), ("FEY", "Feyenoord"), ("GAL", "Galatasaray"), ("LASK", "LASK"), ("LIL", "Lille"),
    ("PSG", "Paris"), ("PSV", "PSV Eindhoven"), ("RCL", "Lens"), ("RMA", "Real Madrid"), ("SAB", "Sabah"), ("SHA", "Schachtar Donezk"),
    ("SLO", "Slovan Bratislava"), ("SLP", "Slavia Prag"), ("SPO", "Sporting"), ("VIK", "Viking"), ("VIL", "Villarreal"),
];

/// The German name of a club that has no league on this site.
pub fn plain<'a>(id: &str, name: &'a str) -> &'a str {
    NAMES.iter().find(|n| n.0 == id).map_or(name, |n| n.1)
}

/// The address of a game. A pairing can come twice in a season, then the later one gets its number.
pub fn game_slug(home: &str, away: &str, matchday: usize) -> String {
    let pair = format!("{home}-{away}");
    if matchday > PHASE { slug(&format!("{pair} {matchday}")) } else { pair }
}

impl Cup {
    pub fn club(&self, id: &str) -> Option<&Club> {
        self.clubs.iter().find(|c| c.id == id)
    }

    /// Place in the table, from 1.
    pub fn place(&self, id: &str) -> usize {
        self.clubs.iter().position(|c| c.id == id).map_or(0, |i| i + 1)
    }

    /// The last matchday with a result.
    pub fn matchday(&self) -> usize {
        self.games.iter().filter(|g| g.score.is_some()).map(|g| g.matchday).max().unwrap_or(0)
    }

    /// The matchday to come, or the last one.
    pub fn coming(&self) -> usize {
        self.games.iter().filter(|g| g.score.is_none()).map(|g| g.matchday).min().unwrap_or(self.matchday())
    }

    /// Clubs by their chance to reach a stage, best first.
    pub fn by_stage(&self, stage: usize) -> Vec<&Club> {
        let mut v: Vec<&Club> = self.clubs.iter().collect();
        v.sort_by(|a, b| b.now.stages[stage].total_cmp(&a.now.stages[stage]));
        v
    }

    /// Points a club is likely to have more than thought before the start.
    pub fn surprise(&self) -> Option<&Club> {
        self.clubs.iter().max_by(|a, b| (a.now.points - a.before.points).total_cmp(&(b.now.points - b.before.points)))
    }

    /// Games to come of the next matchday, those of the strongest clubs first.
    pub fn next(&self) -> Vec<&Game> {
        let day = self.coming();
        let worth = |g: &Game| [&g.home, &g.away].into_iter().filter_map(|id| self.club(id)).map(|c| c.now.stages[2]).fold(1., |a, b| a * (b + 0.01));
        let mut v: Vec<&Game> = self.games.iter().filter(|g| g.matchday == day && g.score.is_none()).collect();
        v.sort_by(|a, b| worth(b).total_cmp(&worth(a)).then_with(|| a.id.cmp(&b.id)));
        v
    }

    pub fn glance(&self) -> Option<Glance> {
        let place = |c: &Club, value: f64| Place { id: c.id.clone(), name: c.name.clone(), slug: c.slug.clone(), colors: vec![], value };
        let titles = self.by_stage(5);
        let mut clubs: Vec<&Club> = self.clubs.iter().collect();
        clubs.sort_by(|a, b| b.before.points.total_cmp(&a.before.points));
        let next = self.next().into_iter().find_map(|g| {
            let [h, d, a] = g.chance?;
            Some(NextGame { slug: g.slug.clone(), date: g.date.clone(), home: place(self.club(&g.home)?, h), away: place(self.club(&g.away)?, a), draw: d })
        });
        let (leader, surprise) = (self.clubs.first()?, self.surprise()?);
        Some(Glance {
            league: ID.into(),
            updated: self.updated.clone(), season: self.season.clone(),
            matchday: self.matchday(),
            clubs: clubs.into_iter().map(|c| place(c, self.place(&c.id) as f64)).collect(),
            leader: place(leader, leader.points.into()),
            favourite: place(titles.first()?, titles.first()?.now.title()),
            surprise: place(surprise, surprise.now.points - surprise.before.points),
            titles: titles.into_iter().filter(|c| c.now.title() >= 0.005).map(|c| (c.id.clone(), c.now.title())).collect(),
            draws: self.draws,
            club_updates: Default::default(),
            record: None,
            next,
            home_games: crate::site::latest_home_games(self.games.iter().filter(|m| m.score.is_some()).map(|m| (m.home.as_str(), m.date.as_str(), m.slug.as_str()))),
        })
    }
}
