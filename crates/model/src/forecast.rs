//! Builds the published forecast: one fit and 50,000 seasons per matchday.
use crate::fit::{Games, Likelihood, Posterior, Settings, THIS_YEAR, day_number, first_day, fit};
use crate::elo;
use crate::math::round;
use crate::rules::Rules;
use crate::sim::{Scores, Simulator, State, Tie, run_parallel, win_points};
use crate::types::*;

pub const SEED: u64 = 271_828;
pub const DRAWS: u32 = 50_000;

/// Published forecast and the uncertainty of each club's defence.
pub fn forecast(history: &History, season: &Season, rules: &Rules, cfg: &Settings, draws: u32) -> Result<(Forecast, Map<f64>), String> {
    let mut teams: Vec<String> = season.teams.iter().map(|t| t.id.clone()).collect();
    teams.sort();
    let place = |c: &str| teams.iter().position(|t| t == c).expect("known club");
    let games = Games::read(history, season, rules);
    let ids: Vec<usize> = teams.iter().map(|c| games.index(c)).collect();
    let prior = games.prior(THIS_YEAR, &ids, cfg.shrinkage);
    let played: Vec<&Match> = season.matches.iter().filter(|m| m.score().is_some()).collect();
    let latest = played.iter().map(|m| m.matchday).max().unwrap_or(0);
    let cutoff = day_number(first_day(season));
    let rounds: Vec<usize> = games.list.iter().map(|g| {
        let same = |m: &&&Match| m.home == games.codes[g.h] && m.away == games.codes[g.a];
        if g.year == THIS_YEAR { played.iter().find(same).map_or(0, |m| m.matchday) } else { 0 }
    }).collect();

    let mut start = prior.mean.clone();
    let mut snapshots = vec![];
    let mut preseason = Map::new();
    let mut current = Map::new();
    let mut baseline = vec![];
    let mut last = None;
    for k in 0..=latest {
        let keep = |i: usize, g: &crate::fit::Game| if g.year < THIS_YEAR { g.day < cutoff } else { rounds[i] <= k };
        let newest = games.list.iter().enumerate().filter(|(i, g)| keep(*i, g)).map(|(_, g)| g.day).max().unwrap_or(cutoff);
        let problem = Likelihood::new(&games, keep, newest.max(cutoff), cfg.half_life, &prior);
        let f = fit(&problem, &start)?;
        let mut posterior = Posterior::new(&f, &games.codes, &teams, cfg.drift);
        let rating = elo::walk(&games.only(keep), elo::STEP, elo::DRAW, |_, _| {});
        posterior.lean(&ids.iter().map(|&i| rating[i]).collect::<Vec<_>>(), cfg.lean);
        let ties: Vec<Tie> = season.matches.iter().map(|m| Tie { home: place(&m.home), away: place(&m.away), state: m.score().filter(|_| m.matchday <= k).map_or(State::Open, |(x, y)| State::Played(x, y)) }).collect();
        let (tally, track) = run_parallel(&Simulator { posterior: &posterior, ties: &ties, rules }, draws, SEED, k == 0);
        current = teams.iter().enumerate().map(|(i, c)| (c.clone(), tally.team(i))).collect::<Map<TeamForecast>>();
        if k == 0 {
            baseline = track;
            preseason = current.clone();
        } else {
            let odds = |t: &TeamForecast| Odds { exp_points: t.exp_points, title: t.title, top4: t.top4, relegation: t.relegation };
            snapshots.push(Snapshot { matchday: k, teams: current.iter().map(|(c, t)| (c.clone(), odds(t))).collect() });
        }
        start = f.p.clone();
        last = Some((posterior, f));
    }
    let (posterior, _) = last.expect("at least the pre-season fit");

    let mut matchups: Map<Map<Pair>> = teams.iter().map(|c| (c.clone(), Map::new())).collect();
    let mut fixtures = vec![];
    for m in &season.matches {
        let s = Scores::of(&posterior, place(&m.home), place(&m.away));
        let share = |f: fn(usize, usize) -> bool| round(s.sum(|x, y| f64::from(f(x, y))), 7);
        let (p_home, p_draw, p_away) = (share(|x, y| x > y), share(|x, y| x == y), share(|x, y| x < y));
        let (exp_home, exp_away) = (round(s.sum(|x, _| x as f64), 6), round(s.sum(|_, y| y as f64), 6));
        if m.score().is_none() {
            let mut cells: Vec<_> = s.iter().collect();
            cells.sort_by(|a, b| b.2.total_cmp(&a.2));
            let top_scores = cells[..5].iter().map(|&(x, y, p)| (x as u8, y as u8, round(p, 7))).collect();
            fixtures.push(Fixture { id: m.id.clone(), p_home, p_draw, p_away, exp_home, exp_away, top_scores });
        }
        let pair = Pair { p_home, p_draw, p_away, exp_home, exp_away, cs_home: share(|_, y| y == 0), cs_away: share(|x, _| x == 0) };
        matchups.get_mut(&m.home).expect("known club").insert(m.away.clone(), pair);
    }

    let order = |t: &Map<TeamForecast>| {
        let mut v = teams.clone();
        v.sort_by(|a, b| t[a].exp_rank.total_cmp(&t[b].exp_rank).then_with(|| a.cmp(b)));
        v
    };
    let (before, now) = (order(&preseason), order(&current));
    let mut calendar: Vec<(usize, &Match)> = season.matches.iter().enumerate().filter(|(_, m)| m.score().is_some()).collect();
    calendar.sort_by_key(|(_, m)| (&m.date, m.matchday, &m.id));
    let performance = teams.iter().map(|c| {
        // Points this club won in every simulated season from the matches it has really played.
        let mut simulated = vec![0u32; draws as usize];
        let mean = |v: &[u32]| v.iter().map(|x| f64::from(*x)).sum::<f64>() / f64::from(draws);
        let (mut points, mut path) = (0, vec![]);
        for (i, m) in calendar.iter().filter(|(_, m)| m.home == *c || m.away == *c) {
            let side = usize::from(m.away == *c);
            let (x, y) = m.score().expect("played");
            points += u32::from(if side == 0 { win_points(x, y) } else { win_points(y, x) });
            for (d, total) in simulated.iter_mut().enumerate() {
                *total += u32::from(baseline[d * season.matches.len() + i][side]);
            }
            path.push(PathPoint { matchday: m.matchday, points, expected_points: round(mean(&simulated), 3) });
        }
        let expected = mean(&simulated);
        let rank = |v: &[String]| v.iter().position(|t| t == c).expect("ranked") + 1;
        (c.clone(), Performance {
            played: path.len(),
            points,
            expected_points: round(expected, 3),
            diff: round(f64::from(points) - expected, 3),
            tail_probability: round(simulated.iter().filter(|s| **s >= points).count() as f64 / f64::from(draws), 6),
            preseason_rank: rank(&before),
            current_rank: rank(&now),
            by_matchday: path,
        })
    }).collect();
    let n = teams.len();
    let defence_cv = teams.iter().enumerate().map(|(i, c)| {
        let own = [(n + i, 1.)];
        (c.clone(), (posterior.covariance(&own, &own) + cfg.drift.powi(2)).exp_m1().sqrt())
    }).collect();
    Ok((Forecast {
        season: season.season.clone(),
        based_on_matches: played.len(),
        matchday: latest,
        draws,
        model_version: "dc-elo-3".into(),
        preseason: Preseason { reconstructed: true, cutoff: first_day(season).into(), teams: preseason },
        current: Current { teams: current },
        snapshots,
        performance,
        fixtures,
        matchups,
        posterior,
    }, defence_cv))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn league(changed: bool) -> (History, Season) {
        let codes = ["A", "B", "C", "D", "E"];
        let (mut results, mut matches) = (vec![], vec![]);
        for h in codes {
            for a in codes.into_iter().filter(|a| *a != h) {
                let i = matches.len();
                let k = 1 + i / 5;
                let score = (k <= 2).then_some((if changed && i == 6 { 8 } else { (i % 3) as u8 }, 0));
                results.push(("2025-10-01".into(), "Matchday 1".into(), h.into(), a.into(), (i % 3) as u8, (i / 2 % 3) as u8));
                matches.push(Match { id: format!("{h}-{a}"), matchday: k, date: format!("2026-09-0{k}"), kickoff: None, home: h.into(), away: a.into(), home_goals: score.map(|s| s.0), away_goals: score.map(|s| s.1), scorers: None });
            }
        }
        let teams = codes.iter().map(|c| Team { id: c.to_string(), name: c.to_string(), colors: vec![] }).collect();
        (History { archive: vec![], seasons: vec![PastSeason { season: "2025-26".into(), competition: "Serie A".into(), results }] }, Season { season: "2026-27".into(), teams, matches })
    }

    #[test]
    fn later_results_never_reach_earlier_snapshots() {
        let cfg = Settings { half_life: 250., shrinkage: 12., drift: 0.09, lean: 0.15 };
        let run = |changed| { let (h, s) = league(changed); forecast(&h, &s, &crate::rules::SERIE_A, &cfg, 200).unwrap().0 };
        let (first, again, other) = (run(false), run(false), run(true));
        assert!(first == again);
        assert!(first.preseason == other.preseason && first.snapshots[0] == other.snapshots[0]);
        assert!(first.current != other.current);
        for f in &first.fixtures {
            assert!((f.p_home + f.p_draw + f.p_away - 1.).abs() < 3e-7);
        }
        let sum = |g: fn(&TeamForecast) -> f64| first.current.teams.values().map(g).sum::<f64>();
        assert!((sum(|t| t.title) - 1.).abs() < 1e-9 && (sum(|t| t.top4) - 4.).abs() < 1e-5 && (sum(|t| t.relegation) - 3.).abs() < 1e-5);
    }
}
