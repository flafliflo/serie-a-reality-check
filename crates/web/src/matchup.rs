//! A player's chances against one opponent.
use crate::data::fc;
use model::site::SitePlayer;
use model::types::{Pair, Rates};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Venue {
    Home,
    Away,
}

impl Venue {
    pub fn code(self) -> &'static str {
        if self == Venue::Home { "home" } else { "away" }
    }
}

#[derive(Clone, Copy)]
pub struct View {
    pub scored: f64,
    pub conceded: f64,
    pub clean_sheet: f64,
    pub win: f64,
}

pub fn pair(home: &str, away: &str) -> &'static Pair {
    &fc().matchups[home][away]
}

pub fn team_view(team: &str, opponent: &str, venue: Venue) -> View {
    if venue == Venue::Home {
        let p = pair(team, opponent);
        View { scored: p.exp_home, conceded: p.exp_away, clean_sheet: p.cs_home, win: p.p_home }
    } else {
        let p = pair(opponent, team);
        View { scored: p.exp_away, conceded: p.exp_home, clean_sheet: p.cs_away, win: p.p_away }
    }
}

/// Chance of 0, 1, 2 and 3 or more goals, from a negative binomial with this mean and shape.
pub fn goal_chances(mean: f64, shape: f64) -> [f64; 4] {
    let step = mean / (shape + mean);
    let p0 = (1. + mean / shape).powf(-shape);
    let p1 = p0 * shape * step;
    let p2 = p1 * (shape + 1.) * step / 2.;
    [p0, p1, p2, (1. - p0 - p1 - p2).max(0.)]
}

pub fn is_keeper(p: &SitePlayer) -> bool {
    p.projection.basis.as_deref() == Some("goalkeeper")
}

#[derive(Clone, Copy)]
pub enum Outcome {
    Goals { chances: [f64; 4], factor: f64, low: f64, high: f64 },
    Keeper,
    Unknown,
}

#[derive(Clone, Copy)]
pub struct Matchup {
    pub chance: f64,
    pub view: View,
    pub outcome: Outcome,
}

pub fn matchup(p: &SitePlayer, opponent: &str, venue: Venue) -> Matchup {
    let view = team_view(&p.team, opponent, venue);
    if is_keeper(p) {
        return Matchup { chance: view.clean_sheet, view, outcome: Outcome::Keeper };
    }
    let Some(r) = &p.projection.rates else { return Matchup { chance: 0., view, outcome: Outcome::Unknown } };
    let factor = view.scored / r.team_mean_lambda;
    let chances = goal_chances(r.current_rate * factor, r.shape);
    // Range: the same game at the low and high ends of the player's scoring rate.
    let at = |rate: f64| 1. - (-rate * factor).exp();
    Matchup { chance: 1. - chances[0], view, outcome: Outcome::Goals { chances, factor, low: at(r.rate_low), high: at(r.rate_high) } }
}

/// Chance of scoring in an average game for the player's club.
pub fn typical(p: &SitePlayer) -> Option<f64> {
    p.projection.rates.as_ref().map(|r: &Rates| 1. - goal_chances(r.current_rate, r.shape)[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn goal_chances_add_up() {
        let c = goal_chances(0.24, 4.);
        assert!((1. - c[0] - 0.207_906_34).abs() < 1e-8);
        assert!((c.iter().sum::<f64>() - 1.).abs() < 1e-12);
    }
}
