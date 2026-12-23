//! Time-weighted, penalised Dixon–Coles likelihood with a Laplace approximation of the uncertainty.
use crate::math::{Matrix, round};
use crate::rules::Rules;
use crate::types::{History, Season};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Year in which the forecast season starts.
pub const THIS_YEAR: i32 = 2026;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub half_life: f64,
    pub shrinkage: f64,
    pub drift: f64,
    /// How far every club moves from its fitted strength towards its Elo rating.
    #[serde(default)]
    pub lean: f64,
}

/// Day of the first match. What happened before it is known to the preseason forecast.
pub fn first_day(season: &Season) -> &str {
    season.matches.iter().map(|m| m.date.as_str()).min().expect("a season has matches")
}

/// Days since 1 January 1970 for an ISO date.
pub fn day_number(iso: &str) -> i64 {
    let part = |r: std::ops::Range<usize>| iso.get(r).and_then(|s| s.parse::<i64>().ok()).expect("ISO date");
    let (y, m, d) = (part(0..4), part(5..7), part(8..10));
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

#[derive(Clone)]
pub struct Game {
    pub day: i64,
    pub year: i32,
    pub h: usize,
    pub a: usize,
    pub x: f64,
    pub y: f64,
}

pub struct Games {
    pub codes: Vec<String>,
    pub list: Vec<Game>,
}

/// Mean and precision of the penalty on every parameter: attacks, defences, base rate, home advantage, rho.
pub struct Prior {
    pub mean: Vec<f64>,
    pub precision: Vec<f64>,
}

impl Games {
    pub fn read(history: &History, season: &Season, rules: &Rules) -> Games {
        let mut rows: Vec<(&str, i32, &str, &str, u8, u8)> = vec![];
        for s in history.seasons.iter().filter(|s| s.competition == rules.name) {
            let year = s.season[..4].parse().expect("season year");
            rows.extend(s.results.iter().map(|(d, _, h, a, x, y)| (d.as_str(), year, h.as_str(), a.as_str(), *x, *y)));
        }
        rows.extend(season.matches.iter().filter_map(|m| m.score().map(|(x, y)| (m.date.as_str(), THIS_YEAR, m.home.as_str(), m.away.as_str(), x, y))));
        let mut list: Vec<(i64, i32, &str, &str, u8, u8)> = rows.into_iter().map(|(d, year, h, a, x, y)| (day_number(d), year, h, a, x, y)).collect();
        list.extend(history.archive.iter().flat_map(|s| s.games.iter().map(|(day, h, a, x, y)| (*day, s.year, h.as_str(), a.as_str(), *x, *y))));
        list.sort_unstable();
        let codes: BTreeSet<&str> = list.iter().flat_map(|r| [r.2, r.3]).chain(season.teams.iter().map(|t| t.id.as_str())).collect();
        let codes: Vec<String> = codes.into_iter().map(String::from).collect();
        let find = |c: &str| codes.iter().position(|x| x == c).expect("known club");
        let list = list.into_iter().map(|(day, year, h, a, x, y)| Game { day, year, h: find(h), a: find(a), x: x as f64, y: y as f64 }).collect();
        Games { codes, list }
    }

    /// The same clubs with only the matches that are known at some point in time.
    pub fn only(&self, keep: impl Fn(usize, &Game) -> bool) -> Games {
        Games { codes: self.codes.clone(), list: self.list.iter().enumerate().filter(|(i, g)| keep(*i, g)).map(|(_, g)| g.clone()).collect() }
    }

    pub fn index(&self, code: &str) -> usize {
        self.codes.iter().position(|c| c == code).expect("known club")
    }

    /// Promoted clubs start from how earlier promoted clubs did, with half the usual certainty.
    pub fn prior(&self, year: i32, entrants: &[usize], strength: f64) -> Prior {
        let n = self.codes.len();
        let mut mean = vec![0.; 2 * n + 3];
        let mut precision = vec![strength; 2 * n + 3];
        precision[2 * n..].copy_from_slice(&[0.05, 0.1, 12.]);
        let mut previous = BTreeSet::new();
        let (mut gf, mut ga, mut games, mut goals, mut sides) = (0., 0., 0., 0., 0.);
        let years: BTreeSet<i32> = self.list.iter().map(|g| g.year).filter(|y| *y < year).collect();
        for y in years {
            let rows: Vec<&Game> = self.list.iter().filter(|g| g.year == y).collect();
            let clubs: BTreeSet<usize> = rows.iter().flat_map(|g| [g.h, g.a]).collect();
            if !previous.is_empty() {
                let promoted: BTreeSet<usize> = clubs.difference(&previous).copied().collect();
                for g in &rows {
                    for (club, f, a) in [(g.h, g.x, g.y), (g.a, g.y, g.x)] {
                        if promoted.contains(&club) {
                            gf += f;
                            ga += a;
                            games += 1.;
                        }
                    }
                    goals += g.x + g.y;
                    sides += 2.;
                }
            }
            previous = clubs;
        }
        let rate = goals / f64::max(1., sides);
        for &i in entrants.iter().filter(|i| !previous.contains(i)) {
            if games > 0. && rate > 0. {
                mean[i] = ((gf + rate) / (games + 1.) / rate).ln();
                mean[n + i] = -((ga + rate) / (games + 1.) / rate).ln();
            }
            precision[i] *= 0.5;
            precision[n + i] *= 0.5;
        }
        Prior { mean, precision }
    }
}

/// One match as the likelihood sees it: both rates and the low-score correction.
struct Terms {
    lh: f64,
    la: f64,
    u: f64,
    v: f64,
    /// Whether the correction depends on the home and on the away rate.
    on_u: f64,
    on_v: f64,
    z: f64,
}

pub struct Likelihood<'a> {
    n: usize,
    games: Vec<(&'a Game, f64)>,
    prior: &'a Prior,
}

impl<'a> Likelihood<'a> {
    pub fn new(games: &'a Games, keep: impl Fn(usize, &Game) -> bool, asof: i64, half_life: f64, prior: &'a Prior) -> Self {
        let games_ = games.list.iter().enumerate().filter(|(i, g)| keep(*i, g)).map(|(_, g)| (g, (((g.day - asof) as f64) / half_life).exp2())).collect();
        Likelihood { n: games.codes.len(), games: games_, prior }
    }

    fn terms(&self, g: &Game, p: &[f64]) -> Terms {
        let n = self.n;
        let lh = p[2 * n] + p[2 * n + 1] + p[g.h] - p[n + g.a];
        let la = p[2 * n] + p[g.a] - p[n + g.h];
        let (u, v) = (lh.exp(), la.exp());
        let low = g.x < 2. && g.y < 2.;
        let on_u = f64::from(low && g.x == 0.);
        let on_v = f64::from(low && g.y == 0.);
        let sign = if g.x == g.y { -1. } else { 1. };
        let z = if low { sign * if on_u > 0. { u } else { 1. } * if on_v > 0. { v } else { 1. } } else { 0. };
        Terms { lh, la, u, v, on_u, on_v, z }
    }

    /// Penalised negative log likelihood and its gradient.
    pub fn objective(&self, p: &[f64]) -> (f64, Vec<f64>) {
        let n = self.n;
        let rho = p[2 * n + 2];
        let (mut loss, mut grad) = (0., vec![0.; p.len()]);
        for (g, w) in &self.games {
            let t = self.terms(g, p);
            // Smooth continuation below the feasible boundary, for the line search only.
            let tau = 1. + rho * t.z;
            let safe = tau.max(1e-5);
            let gap = (tau - safe) / safe;
            let inverse = (1. - gap) / safe;
            loss += w * (t.u + t.v - g.x * t.lh - g.y * t.la - (safe.ln() + gap - 0.5 * gap * gap));
            let corr = w * t.z * inverse;
            let dh = w * (t.u - g.x) - corr * rho * t.on_u;
            let da = w * (t.v - g.y) - corr * rho * t.on_v;
            grad[g.h] += dh;
            grad[g.a] += da;
            grad[n + g.a] -= dh;
            grad[n + g.h] -= da;
            grad[2 * n] += dh + da;
            grad[2 * n + 1] += dh;
            grad[2 * n + 2] -= corr;
        }
        for (i, x) in p.iter().enumerate() {
            let d = x - self.prior.mean[i];
            loss += 0.5 * d * d * self.prior.precision[i];
            grad[i] += self.prior.precision[i] * d;
        }
        (loss, grad)
    }

    pub fn hessian(&self, p: &[f64]) -> Matrix {
        let (n, k) = (self.n, p.len());
        let rho = p[k - 1];
        let mut m = Matrix::zeros(k);
        for i in 0..k {
            m[(i, i)] = self.prior.precision[i];
        }
        for (g, w) in &self.games {
            let t = self.terms(g, p);
            let tau = 1. + rho * t.z;
            let home = [(g.h, 1.), (n + g.a, -1.), (2 * n, 1.), (2 * n + 1, 1.)];
            let away = [(g.a, 1.), (n + g.h, -1.), (2 * n, 1.)];
            let mut add = |row: &[(usize, f64)], scale: f64| {
                if scale != 0. {
                    for &(i, a) in row {
                        for &(j, b) in row {
                            m[(i, j)] += scale * a * b;
                        }
                    }
                }
            };
            add(&home, w * t.u);
            add(&away, w * t.v);
            if t.z != 0. {
                let c = w * t.z / (tau * tau);
                let row: Vec<(usize, f64)> = home.iter().map(|&(i, a)| (i, a * t.on_u)).chain(away.iter().map(|&(i, a)| (i, a * t.on_v))).filter(|r| r.1 != 0.).collect();
                add(&row, -c * rho);
                for (i, a) in row {
                    m[(k - 1, i)] -= c * a;
                    m[(i, k - 1)] -= c * a;
                }
                m[(k - 1, k - 1)] += w * (t.z / tau).powi(2);
            }
        }
        m
    }
}

pub struct Fit {
    pub p: Vec<f64>,
    pub cov: Matrix,
}

fn bounds(i: usize, n: usize) -> (f64, f64) {
    match i as i64 - 2 * n as i64 {
        0 => (-1., 1.2),
        1 => (-1., 1.),
        2 => (-0.18, 0.10),
        _ => (-2., 2.),
    }
}

/// Newton steps with a line search, kept inside the parameter bounds.
pub fn fit(problem: &Likelihood, start: &[f64]) -> Result<Fit, String> {
    let (n, k) = (problem.n, start.len());
    let mut p = start.to_vec();
    let (mut value, mut grad) = problem.objective(&p);
    for _ in 0..100 {
        let mut h = problem.hessian(&p);
        // A parameter pressed against its bound stays there for this step.
        let stuck: Vec<bool> = (0..k).map(|i| { let (lo, hi) = bounds(i, n); (p[i] <= lo && grad[i] > 0.) || (p[i] >= hi && grad[i] < 0.) }).collect();
        for i in (0..k).filter(|i| stuck[*i]) {
            for j in 0..k {
                h[(i, j)] = 0.;
                h[(j, i)] = 0.;
            }
            h[(i, i)] = 1.;
        }
        let mut ridge = 0.;
        let l = loop {
            let mut damped = h.clone();
            (0..k).for_each(|i| damped[(i, i)] += ridge);
            if let Some(l) = damped.cholesky() {
                break l;
            }
            ridge = if ridge == 0. { 1e-3 } else { ridge * 10. };
            if ridge > 1e9 {
                return Err("the fit has no usable curvature".into());
            }
        };
        let free: Vec<f64> = (0..k).map(|i| if stuck[i] { 0. } else { -grad[i] }).collect();
        let step = l.solve(&free);
        if step.iter().fold(0f64, |m, s| m.max(s.abs())) < 1e-10 {
            let full = problem.hessian(&p).cholesky().ok_or("the fit is not at a minimum")?;
            let mut cov = Matrix::zeros(k);
            for j in 0..k {
                let mut unit = vec![0.; k];
                unit[j] = 1.;
                for (i, v) in full.solve(&unit).into_iter().enumerate() {
                    cov[(i, j)] = v;
                }
            }
            return Ok(Fit { p, cov });
        }
        let mut size = 1.;
        loop {
            let next: Vec<f64> = (0..k).map(|i| { let (lo, hi) = bounds(i, n); (p[i] + size * step[i]).clamp(lo, hi) }).collect();
            let (v, g) = problem.objective(&next);
            if v <= value + 1e-9 * value.abs().max(1.) * 1e-3 {
                (p, value, grad) = (next, v, g);
                break;
            }
            size *= 0.5;
            if size < 1e-12 {
                return Err("the fit stopped improving".into());
            }
        }
    }
    Err("the fit did not settle in 100 steps".into())
}

/// Strengths of the season's clubs with their uncertainty, small enough to send to a browser.
/// Order: attack per club, defence per club, base rate, home advantage, rho.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Posterior {
    pub teams: Vec<String>,
    pub mean: Vec<f64>,
    /// Lower Cholesky factor of the covariance, row by row.
    pub root: Vec<f64>,
    pub drift: f64,
}

impl Posterior {
    pub fn new(f: &Fit, codes: &[String], teams: &[String], drift: f64) -> Posterior {
        let n = codes.len();
        let ids: Vec<usize> = teams.iter().map(|t| codes.iter().position(|c| c == t).expect("known club")).collect();
        let pick: Vec<usize> = ids.iter().copied().chain(ids.iter().map(|i| n + i)).chain(2 * n..2 * n + 3).collect();
        let k = pick.len();
        let mut cov = Matrix::zeros(k);
        for i in 0..k {
            for j in 0..k {
                cov[(i, j)] = f.cov[(pick[i], pick[j])];
            }
        }
        let l = cov.cholesky().expect("a covariance matrix");
        Posterior {
            teams: teams.to_vec(),
            mean: pick.iter().map(|&i| round(f.p[i], 7)).collect(),
            root: (0..k).flat_map(|i| (0..=i).map(move |j| (i, j))).map(|c| round(l[c], 7)).collect(),
            drift,
        }
    }

    /// Moves every club part of the way to another rating of the same clubs, given on any scale.
    /// Attack and defence share the step, so that the simulation and the published chances stay one model.
    pub fn lean(&mut self, rating: &[f64], weight: f64) {
        let n = self.teams.len();
        let own: Vec<f64> = (0..n).map(|i| self.mean[i] + self.mean[n + i]).collect();
        let centre = |v: &[f64]| v.iter().sum::<f64>() / n as f64;
        let (a, b) = (centre(&own), centre(rating));
        let spread = |v: &[f64], c: f64| v.iter().map(|x| (x - c).powi(2)).sum::<f64>().sqrt();
        let (wide, other) = (spread(&own, a), spread(rating, b));
        if other > 0. {
            for i in 0..n {
                let step = weight * ((rating[i] - b) * wide / other - (own[i] - a)) / 2.;
                self.mean[i] = round(self.mean[i] + step, 7);
                self.mean[n + i] = round(self.mean[n + i] + step, 7);
            }
        }
    }

    pub fn row(&self, i: usize) -> &[f64] {
        let start = i * (i + 1) / 2;
        &self.root[start..start + i + 1]
    }

    /// Covariance of two weighted sums of parameters.
    pub fn covariance(&self, x: &[(usize, f64)], y: &[(usize, f64)]) -> f64 {
        let mut sum = 0.;
        for &(i, a) in x {
            for &(j, b) in y {
                sum += a * b * self.row(i).iter().zip(self.row(j)).map(|(p, q)| p * q).sum::<f64>();
            }
        }
        sum
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Rng;

    fn synthetic() -> (Games, [f64; 4], [f64; 4]) {
        let mut rng = Rng::new(803);
        let (att, def) = ([-0.4, -0.12, 0.12, 0.4], [0.2, -0.3, 0.3, -0.2]);
        let mut list = vec![];
        for _ in 0..150 {
            for h in 0..4 {
                for a in (0..4).filter(|a| *a != h) {
                    let x = rng.poisson((0.25f64 + att[h] - def[a]).exp()) as f64;
                    let y = rng.poisson((0.05f64 + att[a] - def[h]).exp()) as f64;
                    list.push(Game { day: list.len() as i64, year: 2024, h, a, x, y });
                }
            }
        }
        (Games { codes: ["A", "B", "C", "D"].map(String::from).to_vec(), list }, att, def)
    }

    #[test]
    fn derivatives_and_recovery() {
        let (g, att, def) = synthetic();
        let prior = g.prior(2025, &[0, 1, 2, 3], 4.);
        let l = Likelihood::new(&g, |_, _| true, 1800, 1e5, &prior);
        let mut p: Vec<f64> = (0..11).map(|i| -0.1 + 0.02 * i as f64).collect();
        p[10] = -0.06;
        let (_, grad) = l.objective(&p);
        let hess = l.hessian(&p);
        for i in 0..11 {
            let shifted = |d: f64| { let mut q = p.clone(); q[i] += d; l.objective(&q) };
            let ((up, gu), (down, gd)) = (shifted(1e-5), shifted(-1e-5));
            assert!(((up - down) / 2e-5 - grad[i]).abs() < 1e-4);
            for j in 0..11 {
                assert!(((gu[j] - gd[j]) / 2e-5 - hess[(i, j)]).abs() < 1e-3, "{i} {j}");
            }
        }
        let f = fit(&l, &prior.mean).unwrap();
        for i in 0..4 {
            assert!((f.p[i] - att[i]).abs() < 0.13 && (f.p[4 + i] - def[i]).abs() < 0.13, "{:?}", f.p);
        }
    }

    #[test]
    fn leaning_keeps_the_level_and_the_spread() {
        let mut p = Posterior { teams: ["A", "B", "C"].map(String::from).to_vec(), mean: vec![0.3, 0., -0.3, 0.1, 0., -0.1, 0.1, 0.2, 0.], root: vec![], drift: 0. };
        p.lean(&[1500., 1700., 1600.], 1.);
        let strength: Vec<f64> = (0..3).map(|i| p.mean[i] + p.mean[3 + i]).collect();
        assert!(strength[1] > strength[2] && strength[2] > strength[0]);
        assert!((strength.iter().sum::<f64>()).abs() < 1e-6 && (strength[1] - 0.4).abs() < 1e-6);
    }

    #[test]
    fn dates() {
        assert_eq!(day_number("1970-01-01"), 0);
        assert_eq!(day_number("2026-08-22") - day_number("2024-02-29"), 905);
    }
}
