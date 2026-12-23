//! A plain rating from results alone, with Davidson's draws: a benchmark, and a second opinion on every club.
use crate::fit::{Game, Games};

/// Home advantage on the scale of the ratings.
const HOME: f64 = 0.24;
/// Step and draw share of the ratings the model leans on, the same for every league.
pub const STEP: f64 = 0.18;
pub const DRAW: f64 = 0.85;
/// What is left of a rating after a summer.
const SUMMER: f64 = 0.8;

/// Chance of a home win, a draw and an away win from the difference of two ratings.
pub fn chances(difference: f64, draw: f64) -> [f64; 3] {
    let ratio: f64 = (HOME + difference).exp();
    let weights = [ratio, draw * ratio.sqrt(), 1.];
    let sum: f64 = weights.iter().sum();
    weights.map(|w| w / sum)
}

/// Goes through all matches day by day and shows the ratings from before each day. Returns the last ones.
pub fn walk(g: &Games, k: f64, draw: f64, mut see: impl FnMut(&[Game], &[f64])) -> Vec<f64> {
    let mut rating = vec![0.; g.codes.len()];
    let mut year = 0;
    for day in g.list.chunk_by(|a, b| a.day == b.day) {
        if day[0].year != year {
            rating.iter_mut().for_each(|r| *r *= SUMMER);
            year = day[0].year;
        }
        see(day, &rating);
        let steps: Vec<f64> = day.iter().map(|m| {
            let p = chances(rating[m.h] - rating[m.a], draw);
            let won = if m.x > m.y { 1. } else if m.x == m.y { 0.5 } else { 0. };
            k * (won - p[0] - 0.5 * p[1])
        }).collect();
        for (m, step) in day.iter().zip(steps) {
            rating[m.h] += step;
            rating[m.a] -= step;
        }
    }
    rating
}
