//! Score probabilities for one match and complete simulated seasons.
use crate::fit::Posterior;
use crate::math::{Rng, ln_gamma, round};
use crate::rules::{Order, Rules};
use crate::types::TeamForecast;

const GOALS: usize = 32;

/// Chance of every score, home goals by away goals.
pub struct Scores(Vec<f64>);

fn feasible(rho: f64, u: f64, v: f64) -> f64 {
    rho.max(-0.999 / u.max(v)).min(0.999f64.min(0.999 / (u * v)))
}

impl Scores {
    /// Averages over both uncertain goal rates with three-node Gaussian quadrature.
    pub fn of(p: &Posterior, h: usize, a: usize) -> Scores {
        let n = p.teams.len();
        let x = [(h, 1.), (n + a, -1.), (2 * n, 1.), (2 * n + 1, 1.)];
        let y = [(a, 1.), (n + h, -1.), (2 * n, 1.)];
        let mean = |r: &[(usize, f64)]| r.iter().map(|&(i, w)| w * p.mean[i]).sum::<f64>();
        let wander = 2. * p.drift * p.drift;
        let sx = (p.covariance(&x, &x) + wander).sqrt();
        let slope = if sx > 0. { p.covariance(&x, &y) / sx } else { 0. };
        let sy = (p.covariance(&y, &y) + wander - slope * slope).max(0.).sqrt();
        let nodes = [(-(3f64.sqrt()), 1. / 6.), (0., 2. / 3.), (3f64.sqrt(), 1. / 6.)];
        let logfac: Vec<f64> = (0..GOALS).map(|k| ln_gamma(k as f64 + 1.)).collect();
        let poisson = |rate: f64| -> Vec<f64> { (0..GOALS).map(|k| (rate.ln() * k as f64 - rate - logfac[k]).exp()).collect() };
        let mut m = vec![0.; GOALS * GOALS];
        for (i, wi) in nodes {
            for (j, wj) in nodes {
                let u = (mean(&x) + sx * i).exp();
                let v = (mean(&y) + slope * i + sy * j).exp();
                let (pu, pv) = (poisson(u), poisson(v));
                let shift = pu[1] * pv[1] * feasible(p.mean[2 * n + 2], u, v);
                for (r, a) in pu.iter().enumerate() {
                    for (c, b) in pv.iter().enumerate() {
                        let low = match (r, c) { (0, 0) | (1, 1) => -shift, (0, 1) | (1, 0) => shift, _ => 0. };
                        m[r * GOALS + c] += wi * wj * (a * b + low);
                    }
                }
            }
        }
        let total: f64 = m.iter().sum();
        m.iter_mut().for_each(|v| *v /= total);
        Scores(m)
    }

    pub fn iter(&self) -> impl Iterator<Item = (usize, usize, f64)> + '_ {
        self.0.iter().enumerate().map(|(i, p)| (i / GOALS, i % GOALS, *p))
    }

    pub fn sum(&self, f: impl Fn(usize, usize) -> f64) -> f64 {
        self.iter().map(|(x, y, p)| p * f(x, y)).sum()
    }
}

/// Counts over many simulated seasons. Batches can be added as they finish.
#[derive(Clone)]
pub struct Tally {
    pub draws: u32,
    n: usize,
    down: usize,
    places: Vec<u32>,
    points: Vec<u32>,
}

const MAX_POINTS: usize = 38 * 3 + 1;

impl Tally {
    pub fn new(n: usize, rules: &Rules) -> Tally {
        Tally { draws: 0, n, down: rules.down, places: vec![0; n * n], points: vec![0; n * MAX_POINTS] }
    }

    pub fn add(&mut self, other: &Tally) {
        self.draws += other.draws;
        for (mine, theirs) in [(&mut self.places, &other.places), (&mut self.points, &other.points)] {
            mine.iter_mut().zip(theirs).for_each(|(a, b)| *a += b);
        }
    }

    pub fn team(&self, i: usize) -> TeamForecast {
        let share = |k: u32| f64::from(k) / f64::from(self.draws.max(1));
        let places = &self.places[i * self.n..(i + 1) * self.n];
        let points = &self.points[i * MAX_POINTS..(i + 1) * MAX_POINTS];
        let quantile = |q: f64| {
            let target = (q * f64::from(self.draws.saturating_sub(1))).round() as u32;
            let mut seen = 0;
            points.iter().position(|c| { seen += c; seen > target }).unwrap_or(0) as u32
        };
        let average = |c: &[u32]| c.iter().enumerate().map(|(k, c)| k as f64 * f64::from(*c)).sum::<f64>() / f64::from(self.draws.max(1));
        TeamForecast {
            exp_points: round(average(points), 3),
            p10: quantile(0.1),
            p50: quantile(0.5),
            p90: quantile(0.9),
            exp_rank: round(average(places) + 1., 4),
            positions: places.iter().map(|c| round(share(*c), 6)).collect(),
            title: share(places[0]),
            top4: round(share(places.iter().take(4).sum()), 6),
            relegation: round(share(places[self.n.saturating_sub(self.down)..].iter().sum()), 6),
        }
    }
}

#[derive(Clone, Copy)]
pub struct Tie {
    pub home: usize,
    pub away: usize,
    pub state: State,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Winner {
    Home,
    Draw,
    Away,
}

/// What is known about a match before a season is played out.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Open,
    Played(u8, u8),
    /// The visitor decided who wins. The score stays random.
    Picked(Winner),
}

/// Points per side and match in every draw, kept only for the pre-season baseline.
pub type Track = Vec<[u8; 2]>;

pub struct Simulator<'a> {
    pub posterior: &'a Posterior,
    pub ties: &'a [Tie],
    pub rules: &'a Rules,
}

impl Simulator<'_> {
    /// Plays the season out `draws` times. Each draw picks one set of club strengths for all its matches.
    pub fn run(&self, draws: u32, rng: &mut Rng, tally: &mut Tally, mut track: Option<&mut Track>) {
        let p = self.posterior;
        let (n, k) = (p.teams.len(), p.mean.len());
        let mut z = vec![0.; k];
        let mut s = vec![0.; k];
        // Goal rates as products, so that each draw needs few exponentials.
        let (mut home, mut away) = (vec![0.; n], vec![0.; n]);
        let mut wall = vec![0.; n];
        let mut table = Table::new(n, self.rules.order);
        for _ in 0..draws {
            z.iter_mut().for_each(|z| *z = rng.normal());
            for i in 0..k {
                s[i] = p.mean[i] + p.row(i).iter().zip(&z).map(|(l, z)| l * z).sum::<f64>();
                if i < 2 * n {
                    s[i] += p.drift * rng.normal();
                }
            }
            for i in 0..n {
                away[i] = (s[2 * n] + s[i]).exp();
                home[i] = away[i] * s[2 * n + 1].exp();
                wall[i] = (-s[n + i]).exp();
            }
            table.clear();
            for t in self.ties {
                let mut draw = || draw_score(home[t.home] * wall[t.away], away[t.away] * wall[t.home], s[2 * n + 2], rng);
                let (x, y) = match t.state {
                    State::Played(x, y) => (x, y),
                    State::Open => draw(),
                    State::Picked(w) => (0..60).map(|_| draw()).find(|(x, y)| winner(*x, *y) == w).unwrap_or(match w {
                        Winner::Home => (1, 0),
                        Winner::Draw => (1, 1),
                        Winner::Away => (0, 1),
                    }),
                };
                table.add(t.home, t.away, x, y);
                if let Some(track) = track.as_deref_mut() {
                    track.push([win_points(x, y), win_points(y, x)]);
                }
            }
            table.sort(rng);
            for (place, &team) in table.order.iter().enumerate() {
                tally.places[team * n + place] += 1;
                tally.points[team * MAX_POINTS + table.points[team] as usize] += 1;
            }
            tally.draws += 1;
        }
    }
}

/// Shares the draws between all processor cores. The batches are fixed, so the result does not depend on the machine.
pub fn run_parallel(sim: &Simulator, draws: u32, seed: u64, track: bool) -> (Tally, Track) {
    const BATCH: u32 = 2_500;
    let batches: Vec<u64> = (0..u64::from(draws.div_ceil(BATCH))).collect();
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get());
    let one = |b: u64| {
        let (mut tally, mut path) = (Tally::new(sim.posterior.teams.len(), sim.rules), vec![]);
        let size = BATCH.min(draws - b as u32 * BATCH);
        sim.run(size, &mut Rng::new(seed + b), &mut tally, track.then_some(&mut path));
        (tally, path)
    };
    let parts: Vec<(Tally, Track)> = std::thread::scope(|scope| {
        let hands: Vec<_> = batches.chunks(batches.len().div_ceil(workers).max(1)).map(|c| scope.spawn(move || c.iter().map(|b| one(*b)).collect::<Vec<_>>())).collect();
        hands.into_iter().flat_map(|h| h.join().expect("a simulation thread")).collect()
    });
    let (mut tally, mut path) = (Tally::new(sim.posterior.teams.len(), sim.rules), vec![]);
    for (t, p) in parts {
        tally.add(&t);
        path.extend(p);
    }
    (tally, path)
}

fn winner(x: u8, y: u8) -> Winner {
    match x.cmp(&y) {
        std::cmp::Ordering::Greater => Winner::Home,
        std::cmp::Ordering::Equal => Winner::Draw,
        std::cmp::Ordering::Less => Winner::Away,
    }
}

pub fn win_points(f: u8, a: u8) -> u8 {
    match f.cmp(&a) {
        std::cmp::Ordering::Greater => 3,
        std::cmp::Ordering::Equal => 1,
        std::cmp::Ordering::Less => 0,
    }
}

/// Two Poisson counts, then the exact low-score shift between 0–0, 0–1, 1–0 and 1–1.
pub(crate) fn draw_score(u: f64, v: f64, rho: f64, rng: &mut Rng) -> (u8, u8) {
    let (x, y) = (rng.poisson(u), rng.poisson(v));
    let rho = feasible(rho, u, v);
    let y = if x < 2 && y < 2 {
        let q = rng.uniform();
        match (x, y) {
            (0, 0) if q < rho * u * v => 1,
            (1, 0) if q < -rho * v => 1,
            (1, 1) if q < rho => 0,
            (0, 1) if q < -rho * u => 0,
            _ => y,
        }
    } else {
        y
    };
    (x.min(255) as u8, y.min(255) as u8)
}

struct Table {
    n: usize,
    rule: Order,
    points: Vec<i32>,
    gf: Vec<i32>,
    ga: Vec<i32>,
    /// Points and goal difference of one club against another.
    direct: Vec<(i32, i32)>,
    order: Vec<usize>,
    keys: Vec<[i32; 5]>,
    lottery: Vec<u64>,
}

impl Table {
    fn new(n: usize, rule: Order) -> Table {
        Table { n, rule, points: vec![0; n], gf: vec![0; n], ga: vec![0; n], direct: vec![(0, 0); n * n], order: (0..n).collect(), keys: vec![[0; 5]; n], lottery: vec![0; n] }
    }

    fn clear(&mut self) {
        for v in [&mut self.points, &mut self.gf, &mut self.ga] {
            v.fill(0);
        }
        self.direct.fill((0, 0));
    }

    fn add(&mut self, h: usize, a: usize, x: u8, y: u8) {
        for (i, j, f, g) in [(h, a, x, y), (a, h, y, x)] {
            let pts = i32::from(win_points(f, g));
            self.points[i] += pts;
            self.gf[i] += i32::from(f);
            self.ga[i] += i32::from(g);
            let d = &mut self.direct[i * self.n + j];
            *d = (d.0 + pts, d.1 + i32::from(f) - i32::from(g));
        }
    }

    /// Points first, a lottery last. The rules say what comes in between.
    fn sort(&mut self, rng: &mut Rng) {
        let n = self.n;
        for i in 0..n {
            let (mut mp, mut mg) = (0, 0);
            for j in 0..n {
                if self.points[j] == self.points[i] {
                    let d = self.direct[i * n + j];
                    mp += d.0;
                    mg += d.1;
                }
            }
            let (points, difference, goals) = (-self.points[i], self.ga[i] - self.gf[i], -self.gf[i]);
            self.keys[i] = match self.rule {
                Order::DirectFirst => [points, -mp, -mg, difference, goals],
                Order::DifferenceFirst => [points, difference, goals, -mp, 0],
            };
            self.lottery[i] = rng.bits();
        }
        let (keys, lottery) = (&self.keys, &self.lottery);
        self.order.sort_unstable_by_key(|&i| (keys[i], lottery[i]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn head_to_head_comes_before_overall_difference() {
        // A and B are level on points and split their games, but B won by more. A is better overall.
        let mut t = Table::new(3, Order::DirectFirst);
        for (h, a, x, y) in [(0, 1, 1, 0), (1, 0, 2, 0), (0, 2, 9, 0), (2, 0, 0, 5), (1, 2, 1, 0), (2, 1, 0, 1)] {
            t.add(h, a, x, y);
        }
        assert_eq!(t.points, [9, 9, 0]);
        t.sort(&mut Rng::new(1));
        assert_eq!(t.order, [1, 0, 2]);
        t.rule = Order::DifferenceFirst;
        t.sort(&mut Rng::new(1));
        assert_eq!(t.order, [0, 1, 2]);
    }

    #[test]
    fn simulated_scores_follow_the_score_matrix() {
        // No parameter uncertainty, so both ways of computing a match must agree.
        let p = Posterior { teams: vec!["A".into(), "B".into()], mean: vec![0.2, -0.1, 0.1, 0., 0.1, 0.2, -0.12], root: vec![0.; 28], drift: 0. };
        let m = Scores::of(&p, 0, 1);
        let mut rng = Rng::new(5);
        let (u, v) = ((0.1f64 + 0.2 + 0.2).exp(), (0.1f64 - 0.1 - 0.1).exp());
        let n = 400_000;
        let mut seen = [[0u32; 2]; 2];
        for _ in 0..n {
            let (x, y) = draw_score(u, v, -0.12, &mut rng);
            if x < 2 && y < 2 {
                seen[x as usize][y as usize] += 1;
            }
        }
        for (x, y, prob) in m.iter().filter(|c| c.0 < 2 && c.1 < 2) {
            assert!((f64::from(seen[x][y]) / f64::from(n) - prob).abs() < 0.003, "{x}-{y}");
        }
    }

    #[test]
    fn every_place_is_taken_once() {
        let p = Posterior { teams: ["A", "B", "C", "D"].map(String::from).to_vec(), mean: vec![0.; 11], root: vec![0.; 66], drift: 0.2 };
        let ties: Vec<Tie> = (0..4).flat_map(|h| (0..4).filter(move |a| *a != h).map(move |a| Tie { home: h, away: a, state: if h == 0 { State::Picked(Winner::Home) } else { State::Open } })).collect();
        let mut tally = Tally::new(4, &crate::rules::SERIE_A);
        Simulator { posterior: &p, ties: &ties, rules: &crate::rules::SERIE_A }.run(500, &mut Rng::new(2), &mut tally, None);
        let teams: Vec<_> = (0..4).map(|i| tally.team(i)).collect();
        for place in 0..4 {
            assert!((teams.iter().map(|t| t.positions[place]).sum::<f64>() - 1.).abs() < 1e-9);
        }
        assert!((teams.iter().map(|t| t.top4).sum::<f64>() - 4.).abs() < 1e-9);
        // Everybody is among the first six of four.
        assert!(teams.iter().all(|t| (t.europe() - 1.).abs() < 1e-9));
        assert!(teams[0].title > 0.5 && teams[0].p10 >= 9);
    }
}
