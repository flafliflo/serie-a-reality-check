//! Tunes the model on three seasons and measures it on later matches it has never seen.
use crate::Result;
use model::{
    fit::{Games, Likelihood, Posterior, Settings, fit},
    math::{Rng, round},
    players::project,
    rules::Rules,
    sim::{Scores, Simulator, State, Tie, run_parallel, win_points},
    types::*,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

const TUNE: [i32; 3] = [2022, 2023, 2024];
const METRICS: [&str; 3] = ["logLoss", "rps", "brier"];

/// Chance of a home win, a draw and an away win.
type Chances = [f64; 3];

fn outcome(x: f64, y: f64) -> usize {
    if x > y { 0 } else if x == y { 1 } else { 2 }
}

fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len() as f64
}

/// Linear interpolation between the two nearest values.
pub(crate) fn quantile(v: &mut [f64], q: f64) -> f64 {
    v.sort_by(f64::total_cmp);
    let at = q * (v.len() - 1) as f64;
    let low = v[at as usize];
    low + (v[at.ceil() as usize] - low) * at.fract()
}

pub(crate) fn losses(p: &Chances, y: usize) -> [f64; 3] {
    let e: Vec<f64> = (0..3).map(|i| p[i] - f64::from(i == y)).collect();
    [-p[y].max(1e-15).ln(), (e[0].powi(2) + (e[0] + e[1]).powi(2)) / 2., e.iter().map(|e| e * e).sum()]
}

fn in_years(g: &Games, years: &[i32]) -> Vec<usize> {
    (0..g.list.len()).filter(|&i| years.contains(&g.list[i].year)).collect()
}

/// The model's settings: chosen on 2016/17 to 2021/22, confirmed on the three seasons after (`research`).
const SETTINGS: Settings = Settings { half_life: 365., shrinkage: 5., drift: 0.06, lean: 0.15 };

/// Predicts every match day of the given seasons from earlier days only.
fn walk(g: &Games, years: &[i32], cfg: &Settings) -> Result<Vec<Chances>> {
    let mut out = vec![];
    let mut ratings = BTreeMap::new();
    model::elo::walk(g, model::elo::STEP, model::elo::DRAW, |day, r| {
        if years.contains(&day[0].year) {
            ratings.insert(day[0].day, r.to_vec());
        }
    });
    for &year in years {
        let season = in_years(g, &[year]);
        let clubs: Vec<usize> = season.iter().flat_map(|&i| [g.list[i].h, g.list[i].a]).collect::<BTreeSet<_>>().into_iter().collect();
        let names: Vec<String> = clubs.iter().map(|&i| g.codes[i].clone()).collect();
        let place = |club: usize| clubs.binary_search(&club).expect("a club of the season");
        let prior = g.prior(year, &clubs, cfg.shrinkage);
        let mut start = prior.mean.clone();
        for day in season.iter().map(|&i| g.list[i].day).collect::<BTreeSet<_>>() {
            let f = fit(&Likelihood::new(g, |_, m| m.day < day, day, cfg.half_life, &prior), &start)?;
            let mut p = Posterior::new(&f, &g.codes, &names, cfg.drift);
            p.lean(&clubs.iter().map(|&i| ratings[&day][i]).collect::<Vec<_>>(), cfg.lean);
            for m in season.iter().map(|&i| &g.list[i]).filter(|m| m.day == day) {
                let s = Scores::of(&p, place(m.h), place(m.a));
                let share = |k: usize| s.sum(|x, y| f64::from(outcome(x as f64, y as f64) == k));
                out.push([share(0), share(1), share(2)]);
            }
            start = f.p;
        }
    }
    Ok(out)
}

/// Outcome shares so far, and an Elo rating with Davidson's draws. Both for every match.
pub(crate) fn benchmarks(g: &Games, k: f64, draw: f64) -> (Vec<Chances>, Vec<Chances>) {
    let mut counts = [1.; 3];
    let (mut base, mut elo) = (vec![], vec![]);
    model::elo::walk(g, k, draw, |day, rating| {
        let total: f64 = counts.iter().sum();
        for m in day {
            base.push(counts.map(|c| c / total));
            elo.push(model::elo::chances(rating[m.h] - rating[m.a], draw));
        }
        day.iter().for_each(|m| counts[outcome(m.x, m.y)] += 1.);
    });
    (base, elo)
}

pub(crate) fn summary(models: [(&str, &[Chances]); 3], truth: &[usize], days: &[i64]) -> Value {
    let loss: Vec<Vec<[f64; 3]>> = models.iter().map(|(_, p)| p.iter().zip(truth).map(|(p, y)| losses(p, *y)).collect()).collect();
    let average = |m: usize, i: usize| mean(&loss[m].iter().map(|l| l[i]).collect::<Vec<_>>());
    let scores: Map<Value> = models.iter().enumerate().map(|(m, (name, _))| (name.to_string(), (0..3).map(|i| (METRICS[i].to_string(), json!(round(average(m, i), 6)))).collect())).collect();
    let calibration: Map<Value> = models.iter().map(|(name, p)| {
        let bins: Vec<Value> = (0..5).map(|bin| {
            let events: Map<Value> = ["home", "draw", "away"].iter().enumerate().map(|(j, event)| {
                let hits: Vec<(f64, f64)> = p.iter().zip(truth).filter(|(p, _)| ((p[j] * 5.) as usize).min(4) == bin).map(|(p, y)| (p[j], f64::from(*y == j))).collect();
                let part = |f: fn(&(f64, f64)) -> f64| (!hits.is_empty()).then(|| round(mean(&hits.iter().map(f).collect::<Vec<_>>()), 5));
                (event.to_string(), json!({"n": hits.len(), "predicted": part(|h| h.0), "observed": part(|h| h.1)}))
            }).collect();
            json!({"lower": round(bin as f64 / 5., 1), "upper": round((bin + 1) as f64 / 5., 1), "events": events})
        }).collect();
        (name.to_string(), json!(bins))
    }).collect();
    // Whole match days are drawn again, because matches of one day are not independent.
    let blocks: Vec<Vec<usize>> = days.iter().collect::<BTreeSet<_>>().into_iter().map(|d| (0..days.len()).filter(|&i| days[i] == *d).collect()).collect();
    let mut rng = Rng::new(model::forecast::SEED);
    let samples: Vec<Vec<usize>> = (0..2000).map(|_| blocks.iter().map(|_| (rng.uniform() * blocks.len() as f64) as usize % blocks.len()).collect()).collect();
    let differences: Map<Value> = [(0, 1), (0, 2), (1, 2)].into_iter().map(|(a, b)| {
        let metrics: Map<Value> = (0..3).map(|i| {
            let sums: Vec<f64> = blocks.iter().map(|d| d.iter().map(|&g| loss[a][g][i] - loss[b][g][i]).sum()).collect();
            let mut again: Vec<f64> = samples.iter().map(|s| s.iter().map(|&d| sums[d]).sum::<f64>() / s.iter().map(|&d| blocks[d].len()).sum::<usize>() as f64).collect();
            let interval = [0.025, 0.975].map(|q| round(quantile(&mut again, q), 6));
            (METRICS[i].to_string(), json!({"mean": round(average(a, i) - average(b, i), 6), "ci95": interval}))
        }).collect();
        (format!("{}-{}", models[a].0, models[b].0), json!(metrics))
    }).collect();
    json!({"matches": truth.len(), "scores": scores, "pairedDifferences": differences, "calibration": calibration, "dcBeatsEloLogLoss": average(0, 0) < average(1, 0)})
}

/// Points and matches per club and season.
type Tables = BTreeMap<i32, BTreeMap<usize, (f64, u32)>>;

fn tables(g: &Games) -> Tables {
    let mut out = Tables::new();
    for m in &g.list {
        let season = out.entry(m.year).or_default();
        for (club, f, a) in [(m.h, m.x, m.y), (m.a, m.y, m.x)] {
            let row = season.entry(club).or_default();
            row.0 += f64::from(win_points(f as u8, a as u8));
            row.1 += 1;
        }
    }
    out
}

/// Forecasts a past season before its first match, next to last season's points as a plain guess.
fn preseason(g: &Games, year: i32, cfg: &Settings, tables: &Tables, rules: &Rules) -> Result<Value> {
    let (now, before) = (&tables[&year], &tables[&(year - 1)]);
    let ids: Vec<usize> = now.keys().copied().collect();
    let names: Vec<String> = ids.iter().map(|&i| g.codes[i].clone()).collect();
    let start = g.list.iter().filter(|m| m.year == year).map(|m| m.day).min().ok_or("an empty season")?;
    let prior = g.prior(year, &ids, cfg.shrinkage);
    let f = fit(&Likelihood::new(g, |_, m| m.day < start, start, cfg.half_life, &prior), &prior.mean)?;
    let mut posterior = Posterior::new(&f, &g.codes, &names, cfg.drift);
    let rating = model::elo::walk(&g.only(|_, m| m.day < start), model::elo::STEP, model::elo::DRAW, |_, _| {});
    posterior.lean(&ids.iter().map(|&i| rating[i]).collect::<Vec<_>>(), cfg.lean);
    let n = ids.len();
    let ties: Vec<Tie> = (0..n).flat_map(|home| (0..n).filter(move |a| *a != home).map(move |away| Tie { home, away, state: State::Open })).collect();
    let (tally, _) = run_parallel(&Simulator { posterior: &posterior, ties: &ties, rules }, model::forecast::DRAWS, model::forecast::SEED, false);
    let rounds = 2 * (rules.clubs as u32 - 1);
    // How wrong the plain guess was in complete seasons before this one.
    let (mut residuals, mut promoted) = (vec![], vec![]);
    for (_, pair) in tables.keys().zip(tables.values().collect::<Vec<_>>().windows(2)).filter(|(y, _)| **y + 1 < year) {
        let (old, new) = (pair[0], pair[1]);
        let full: Vec<(&usize, f64)> = new.iter().filter(|(_, r)| r.1 == rounds).map(|(i, r)| (i, r.0)).collect();
        let newcomers: Vec<f64> = full.iter().filter(|(i, _)| !old.contains_key(*i)).map(|r| r.1).collect();
        residuals.extend(full.iter().filter_map(|(i, p)| old.get(*i).filter(|r| r.1 == rounds).map(|r| p - r.0)));
        if !promoted.is_empty() {
            residuals.extend(newcomers.iter().map(|p| p - mean(&promoted)));
        }
        promoted.extend(newcomers);
    }
    let (low, high) = (quantile(&mut residuals, 0.1), quantile(&mut residuals, 0.9));
    // A missing last match could have brought 0, 1 or 3 points. The error is then a range.
    let open = |missing: bool| if missing { &[0., 1., 3.][..] } else { &[0.][..] };
    let check = |plain: bool| {
        let (mut best, mut worst, mut sure, mut maybe) = (vec![], vec![], vec![], vec![]);
        for (i, id) in ids.iter().enumerate() {
            let (points, played) = now[id];
            let t = tally.team(i);
            let guesses: Vec<(f64, f64, f64)> = if plain {
                let (p, games) = before.get(id).copied().unwrap_or((mean(&promoted), rounds));
                open(games < rounds).iter().map(|d| (p + d, p + d + low, p + d + high)).collect()
            } else {
                vec![(t.exp_points, t.p10.into(), t.p90.into())]
            };
            let cases: Vec<(f64, f64)> = guesses.iter().flat_map(|(v, lo, hi)| open(played == rounds - 1).iter().map(move |d| ((points + d - v).abs(), f64::from((*lo..=*hi).contains(&(points + d)))))).collect();
            let fold = |f: fn(f64, f64) -> f64, k: fn(&(f64, f64)) -> f64| cases.iter().map(k).reduce(f).unwrap_or(f64::NAN);
            best.push(fold(f64::min, |c| c.0));
            worst.push(fold(f64::max, |c| c.0));
            sure.push(fold(f64::min, |c| c.1));
            maybe.push(fold(f64::max, |c| c.1));
        }
        let pair = |a: &[f64], b: &[f64]| (round(mean(a), 4), round(mean(b), 4));
        let (mae, cover) = (pair(&best, &worst), pair(&sure, &maybe));
        let single = |p: (f64, f64)| (p.0 == p.1).then_some(p.0);
        json!({"pointsMAE": single(mae), "maeBounds": mae, "coverage80": single(cover), "coverageBounds": cover})
    };
    Ok(json!({"dc": check(false), "baseline": check(true)}))
}

/// Compares the scoring rates known in August with a plain average per position.
fn player_check(players: &Players, season: &Season, rules: &Rules) -> Value {
    let level = Pair { p_home: 0., p_draw: 0., p_away: 0., exp_home: 1., exp_away: 1., cs_home: 0., cs_away: 0. };
    let ids = || season.teams.iter().map(|t| t.id.clone());
    let pairs = ids().map(|t| (t.clone(), ids().filter(|o| *o != t).map(|o| (o, level.clone())).collect())).collect();
    let p = project(players, season, &pairs, &Map::new(), rules);
    let deviance = |goals: f64, expected: f64| 2. * (if goals > 0. { goals * (goals / expected).ln() } else { 0. } - goals + expected);
    let (mut own, mut plain) = (vec![], vec![]);
    for row in &players.players {
        let one = &p.players[&row.id];
        if let (Some(rates), Some(apps), Some(goals), Some(basis)) = (&one.rates, row.apps.filter(|a| *a > 0), row.goals, &one.basis) {
            let (apps, goals) = (f64::from(apps), f64::from(goals));
            own.push(deviance(goals, rates.preseason_rate * apps));
            plain.push(deviance(goals, p.position_priors[basis].mean * apps));
        }
    }
    json!({"players": own.len(), "preseasonPoissonDeviance": round(mean(&own), 5), "positionAveragePoissonDeviance": round(mean(&plain), 5), "preseasonBetter": mean(&own) < mean(&plain)})
}

/// What the model says about every played game of this season when it knows earlier results only.
pub fn calls(history: &History, season: &Season, rules: &Rules, cfg: &Settings) -> Result<Map<Chances>> {
    let g = Games::read(history, season, rules);
    let Some(year) = season.season.get(..4).and_then(|y| y.parse().ok()) else { return Err("a season without a year".into()) };
    let ids: BTreeMap<(&str, &str), &str> = season.matches.iter().map(|m| ((m.home.as_str(), m.away.as_str()), m.id.as_str())).collect();
    let mut games: Vec<usize> = in_years(&g, &[year]);
    // In the order in which `walk` answers.
    games.sort_by_key(|&i| g.list[i].day);
    games.into_iter().zip(walk(&g, &[year], cfg)?).map(|(i, p)| {
        let (home, away) = (&g.codes[g.list[i].h], &g.codes[g.list[i].a]);
        let id = ids.get(&(home.as_str(), away.as_str())).ok_or_else(|| format!("no game {home} against {away}"))?;
        Ok((id.to_string(), p.map(|x| round(x, 4))))
    }).collect()
}

pub fn run(history: &History, season: &Season, players: &Players, rules: &Rules) -> Result<Value> {
    let g = Games::read(history, season, rules);
    let truth = |ids: &[usize]| -> Vec<usize> { ids.iter().map(|&i| outcome(g.list[i].x, g.list[i].y)).collect() };
    let tuning = in_years(&g, &TUNE);
    let known = truth(&tuning);
    let log_loss = |p: &[Chances], keep: &dyn Fn(i32) -> bool| {
        let own: Vec<f64> = p.iter().zip(&known).zip(&tuning).filter(|(_, i)| keep(g.list[**i].year)).map(|((p, y), _)| losses(p, *y)[0]).collect();
        mean(&own)
    };
    let chosen = SETTINGS;
    let grid = [(chosen, walk(&g, &TUNE, &chosen)?)];
    let mut elos = vec![];
    for k in [0.09, 0.18, 0.30] {
        for draw in [0.65, 0.85] {
            let elo = benchmarks(&g, k, draw).1;
            elos.push((log_loss(&tuning.iter().map(|&i| elo[i]).collect::<Vec<_>>(), &|_| true), k, draw));
        }
    }
    let &(_, k, draw) = elos.iter().min_by(|a, b| a.0.total_cmp(&b.0)).expect("candidates");
    let (base, elo) = benchmarks(&g, k, draw);
    let mut evaluation = Map::new();
    for year in [2025, 2026] {
        let ids = in_years(&g, &[year]);
        let own = walk(&g, &[year], &chosen)?;
        let pick = |all: &[Chances]| -> Vec<Chances> { ids.iter().map(|&i| all[i]).collect() };
        let days: Vec<i64> = ids.iter().map(|&i| g.list[i].day).collect();
        evaluation.insert(year.to_string(), summary([("dc", &own), ("elo", &pick(&elo)), ("base", &pick(&base))], &truth(&ids), &days));
    }
    let tables = tables(&g);
    let mut before = Map::new();
    for year in [2023, 2024, 2025] {
        before.insert(year.to_string(), preseason(&g, year, &chosen, &tables, rules)?);
    }
    let tuning: Vec<Value> = grid.iter().map(|(s, p)| json!({"settings": s, "logLoss": log_loss(p, &|_| true), "bySeason": TUNE.iter().map(|t| (t.to_string(), log_loss(p, &|y| y == *t))).collect::<Map<f64>>()})).collect();
    Ok(json!({
        "modelVersion": "dc-elo-3",
        "settings": chosen,
        "elo": {"k": k, "draw": draw, "home": 0.24, "offseasonRetention": 0.8},
        "tuning": tuning,
        "eloTuning": elos.iter().map(|(v, k, d)| json!({"logLoss": v, "k": k, "draw": d})).collect::<Vec<_>>(),
        "evaluation": evaluation,
        "preseason": before,
        "playerCheck": player_check(players, season, rules),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_losses() {
        let l = losses(&[0.5, 0.3, 0.2], 0);
        assert!((l[0] - 0.693147).abs() < 1e-6 && (l[1] - (0.25 + 0.04) / 2.).abs() < 1e-12 && (l[2] - 0.38).abs() < 1e-12);
        assert_eq!(quantile(&mut [3., 1., 2., 4.], 0.5), 2.5);
    }
}
