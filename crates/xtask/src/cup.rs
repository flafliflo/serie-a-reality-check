//! Puts the numbers of the Champions League together for the website.
use crate::{Result, clip, pages::League, read_clips, read_videos};
use model::cup::{Chances, Club, Cup, Game, Trial, game_slug, plain};
use model::site::{Goal, GoalKind};
use model::types::{Map, Season};
use serde::{Deserialize, de::DeserializeOwned};
use std::{fs, path::Path};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Odds {
    expected_points: f64,
    top8: f64,
    playoffs: f64,
    round_of16: f64,
    quarterfinal: f64,
    semifinal: f64,
    #[serde(rename = "final")]
    last: f64,
    winner: f64,
}

impl Odds {
    fn chances(&self) -> Chances {
        Chances { points: self.expected_points, direct: self.top8, stages: [self.top8 + self.playoffs, self.round_of16, self.quarterfinal, self.semifinal, self.last, self.winner] }
    }
}

#[derive(Deserialize)]
struct Before {
    teams: Map<Odds>,
}

#[derive(Deserialize)]
struct Row {
    club: String,
    played: u32,
    points: u32,
    goals: u32,
    difference: i32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Fixture {
    id: String,
    p_home: f64,
    p_draw: f64,
    p_away: f64,
}

#[derive(Deserialize)]
struct Forecast {
    draws: u32,
    preseason: Before,
    table: Vec<Row>,
    teams: Map<Odds>,
    fixtures: Vec<Fixture>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Error {
    log_loss: f64,
}

#[derive(Deserialize)]
struct Tested {
    matches: usize,
    base: Error,
    elo: Error,
    goal: Error,
}

fn read<T: DeserializeOwned>(name: &str) -> Result<T> {
    let path = format!("data/{}/{name}.json", model::cup::ID);
    let bytes = fs::read(&path).map_err(|e| format!("{path}: {e}"))?;
    Ok(serde_json::from_slice(&bytes).map_err(|e| format!("{path}: {e}"))?)
}

/// Clubs that play in a league of this site keep their name and address from there.
pub fn data(leagues: &[League]) -> Result<Cup> {
    let (season, forecast): (Season, Forecast) = (read("season")?, read("forecast")?);
    let mut trials = vec![];
    for (year, test) in read::<Map<serde_json::Value>>("backtest")? {
        if year.starts_with("20") {
            let t: Tested = serde_json::from_value(test)?;
            trials.push(Trial { season: year, games: t.matches, model: t.goal.log_loss, elo: t.elo.log_loss, base: t.base.log_loss });
        }
    }
    let clubs = forecast.table.iter().map(|r| {
        let team = season.teams.iter().find(|t| t.id == r.club).ok_or_else(|| format!("no club {}", r.club))?;
        let own = leagues.iter().find_map(|l| Some((l, l.site.teams.iter().find(|t| t.id == r.club)?)));
        let english = |name: &str| model::address::slug(model::text::club(&r.club, name, 0));
        let odds = |from: &Map<Odds>| from.get(&r.club).map(Odds::chances).ok_or_else(|| format!("no forecast for {}", r.club));
        let name = own.map_or_else(|| plain(&r.club, &team.name), |(_, t)| &t.name).to_string();
        Ok(Club {
            slug: own.map_or_else(|| english(&name), |(l, _)| l.slugs.of(&r.club).into()),
            home: own.map(|(l, _)| (l.rules.id.into(), l.slugs.of(&r.club).into())),
            id: r.club.clone(), name, played: r.played, points: r.points, goals: r.goals,
            against: u32::try_from(i64::from(r.goals) - i64::from(r.difference))?,
            before: odds(&forecast.preseason.teams)?, now: odds(&forecast.teams)?,
        })
    }).collect::<Result<Vec<Club>>>()?;
    let address = |id: &str| clubs.iter().find(|c| c.id == id).map(|c| c.slug.as_str()).ok_or_else(|| format!("no club {id}"));
    // By the number of the game, because a pairing can come twice in a season.
    let folder = Path::new("data").join(model::cup::ID);
    let [videos, elsewhere] = read_videos(&folder.join("videos.json"))?;
    let clips = read_clips(&folder.join("clips.json"))?;
    let games = season.matches.iter().map(|m| {
        let clips = clips.get(&m.id).filter(|_| videos.contains_key(&m.id));
        let scorers = m.scorers.clone().unwrap_or_default();
        let goals = [(true, scorers.home), (false, scorers.away)].into_iter().flat_map(|(home, list)| list.into_iter().map(move |g| Goal {
            home, clip: clip(clips, &g.minute, home), player: model::players::plain(&g.player).into(), minute: g.minute,
            kind: match g.kind.as_str() { "penalty" => GoalKind::Penalty, "ownGoal" => GoalKind::Own, _ => GoalKind::Goal },
        })).collect();
        Ok(Game {
            slug: game_slug(address(&m.home)?, address(&m.away)?, m.matchday),
            chance: forecast.fixtures.iter().find(|f| f.id == m.id && m.score().is_none()).map(|f| [f.p_home, f.p_draw, f.p_away]),
            id: m.id.clone(), matchday: m.matchday, date: m.date.clone(), home: m.home.clone(), away: m.away.clone(), score: m.score(), goals,
            video: videos.get(&m.id).cloned(), watch: elsewhere.get(&m.id).cloned(),
        })
    }).collect::<Result<Vec<Game>>>()?;
    let updated = games.iter().filter(|g| g.score.is_some()).map(|g| g.date.clone()).max().unwrap_or_else(|| "2026-09-08".into());
    Ok(Cup { season: season.season, updated, draws: forecast.draws, clubs, games, trials })
}

/// Clubs and games for the search.
pub fn index(cup: &Cup) -> model::site::Index {
    let place = |id: &str| cup.clubs.iter().position(|c| c.id == id).unwrap_or(0);
    model::site::Index {
        league: model::cup::ID.into(),
        name: model::cup::NAME.into(),
        clubs: cup.clubs.iter().map(|c| (c.id.clone(), c.name.clone(), c.slug.clone())).collect(),
        players: vec![],
        games: cup.games.iter().map(|g| (place(&g.home), place(&g.away), g.date.clone(), g.slug.clone())).collect(),
    }
}
