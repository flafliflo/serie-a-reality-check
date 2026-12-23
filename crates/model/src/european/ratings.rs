//! Strengths of clubs and leagues, learned game by game from domestic and European results.
//!
//! A game compares two clubs; between two countries it also compares their leagues. Every strength is known only up to a
//! variance. A result moves the uncertain parts most, and transfers make every club less certain each summer.
use crate::math::Rng;

#[derive(Clone, Copy)]
pub struct Game {
    pub day: i64,
    pub clubs: [usize; 2],
    pub score: [u8; 2],
    pub neutral: bool,
    pub season: u16, // Zero for domestic matches.
    pub round: usize,
}

#[derive(Clone, Copy)]
struct Effect {
    mean: f64,
    variance: f64,
    day: i64,
}

impl Effect {
    fn new(variance: f64) -> Self {
        Self { mean: 0., variance, day: i64::MIN }
    }

    /// The same strength on a later day: less certain by `yearly` over a year and by `summer` at every first of July.
    fn at(self, day: i64, yearly: f64, summer: f64) -> Self {
        if self.day == i64::MIN || day <= self.day {
            return Self { day: self.day.max(day), ..self };
        }
        let july = |day: i64| ((day - 181) as f64 / 365.25).floor();
        let grown = yearly * (day - self.day) as f64 / 365.25 + summer * (july(day) - july(self.day));
        Self { variance: self.variance + grown, day, ..self }
    }

    fn observe(&mut self, gain: f64, information: f64) {
        self.mean += self.variance * gain;
        self.variance -= self.variance * self.variance * information;
    }
}

/// Variances of the logarithm of the goals. Tuned by `update`'s test `tune` on the games before July 2025.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Config {
    /// How different unknown clubs of a league are.
    pub club: f64,
    /// What a summer adds to that.
    pub summer: f64,
    /// How different unknown leagues are, and what a year adds.
    pub league: f64,
    pub league_year: f64,
    /// How much a club's games gain or lose goals on both sides within a year.
    pub goals_year: f64,
}

pub const TUNED: Config = Config { club: 0.0352, summer: 0.0119, league: 0.088, league_year: 0.00284, goals_year: 0.00563 };

pub struct Ratings {
    country: Vec<usize>,
    clubs: Vec<Effect>,
    totals: Vec<Effect>,
    leagues: Vec<Effect>,
    /// Goals at home, away and games of each league. The last entry is Europe.
    goals: Vec<[f64; 3]>,
    pub config: Config,
}

/// What is known before a game: expected goals without the strengths, their difference and total, and both variances.
struct View {
    base: [f64; 2],
    difference: Effect,
    total: Effect,
}

pub fn outcome([x, y]: [u8; 2]) -> usize {
    match x.cmp(&y) {
        std::cmp::Ordering::Greater => 0,
        std::cmp::Ordering::Equal => 1,
        std::cmp::Ordering::Less => 2,
    }
}

pub fn rates([h, a]: [f64; 2], difference: f64, total: f64) -> [f64; 2] {
    let d = difference.clamp(-1.8, 1.8);
    [h * (total + d).exp(), a * (total - d).exp()]
}

/// Independent Poisson outcomes. The remaining tail above 40 goals is negligible at the bounded rates.
pub fn goal_chances([h, a]: [f64; 2]) -> [f64; 3] {
    let (mut ph, mut pa) = ((-h).exp(), (-a).exp());
    let (mut away_below, mut win, mut draw) = (0., 0., ph * pa);
    for k in 1..=40 {
        away_below += pa;
        ph *= h / k as f64;
        pa *= a / k as f64;
        win += ph * away_below;
        draw += ph * pa;
    }
    [win, draw, (1. - win - draw).max(0.)]
}

impl Ratings {
    pub fn new(country: &[usize], config: Config) -> Self {
        let leagues = 1 + country.iter().max().copied().unwrap_or(0);
        Self {
            country: country.to_vec(),
            clubs: vec![Effect::new(config.club); country.len()],
            totals: vec![Effect::new(0.); country.len()],
            leagues: vec![Effect::new(config.league); leagues],
            goals: vec![[150., 120., 100.]; leagues + 1],
            config,
        }
    }

    fn club(&self, c: usize, day: i64) -> Effect {
        self.clubs[c].at(day, 0., self.config.summer)
    }

    fn total(&self, c: usize, day: i64) -> Effect {
        self.totals[c].at(day, self.config.goals_year, 0.)
    }

    fn league(&self, l: usize, day: i64) -> Effect {
        self.leagues[l].at(day, self.config.league_year, 0.)
    }

    /// Goals of an average game at home and away. On neutral ground both sides share the advantage.
    fn base(&self, group: usize, neutral: bool) -> [f64; 2] {
        let [h, a, n] = self.goals[group];
        if neutral { [(h * a).sqrt() / n; 2] } else { [h / n, a / n] }
    }

    fn group(&self, g: &Game) -> usize {
        if g.season > 0 { self.leagues.len() } else { self.country[g.clubs[0]] }
    }

    fn view(&self, g: &Game) -> View {
        let add = |a: Effect, b: Effect, sign: f64| Effect { mean: a.mean + sign * b.mean, variance: a.variance + b.variance, day: g.day };
        let [h, a] = g.clubs;
        let [ch, ca] = [self.country[h], self.country[a]];
        let mut difference = add(self.club(h, g.day), self.club(a, g.day), -1.);
        if ch != ca {
            difference = add(add(difference, self.league(ch, g.day), 1.), self.league(ca, g.day), -1.);
        }
        View { base: self.base(self.group(g), g.neutral), difference, total: add(self.total(h, g.day), self.total(a, g.day), 1.) }
    }

    /// Chances of a home win, a draw and an away win, over everything the strengths could be.
    pub fn predict(&self, g: &Game) -> [f64; 3] {
        let v = self.view(g);
        let mut out = [0.; 3];
        for (z, w) in [
            (-2.8569700139, 0.0112574113),
            (-1.35562618, 0.222075922),
            (0., 0.5333333334),
            (1.35562618, 0.222075922),
            (2.8569700139, 0.0112574113),
        ] {
            let p = goal_chances(rates(v.base, v.difference.mean + z * v.difference.variance.sqrt(), v.total.mean));
            for (o, p) in out.iter_mut().zip(p) {
                *o += w * p;
            }
        }
        out
    }

    /// Learns from all games of one day at once, so none of them helps to explain another.
    pub fn observe_day(&mut self, day: &[Game]) {
        let steps: Vec<_> = day
            .iter()
            .map(|g| {
                let v = self.view(g);
                let [h, a] = rates(v.base, v.difference.mean, v.total.mean);
                let [x, y] = g.score.map(f64::from);
                // One step of a Kalman filter for the difference and one for the total of the goals.
                let share = |variance: f64| 1. + (h + a) * variance;
                let [d, t] = [share(v.difference.variance), share(v.total.variance)];
                ([(x - y - h + a) / d, (h + a) / d], [(x + y - h - a) / t, (h + a) / t])
            })
            .collect();
        for (g, (difference, total)) in day.iter().zip(steps) {
            let [ch, ca] = g.clubs.map(|c| self.country[c]);
            for (c, sign) in g.clubs.into_iter().zip([1., -1.]) {
                let mut club = self.club(c, g.day);
                club.observe(sign * difference[0], difference[1]);
                self.clubs[c] = Effect { day: g.day, ..club };
                let mut goals = self.total(c, g.day);
                goals.observe(total[0], total[1]);
                self.totals[c] = Effect { day: g.day, ..goals };
                if ch != ca {
                    let l = self.country[c];
                    let mut league = self.league(l, g.day);
                    league.observe(sign * difference[0], difference[1]);
                    self.leagues[l] = Effect { day: g.day, ..league };
                }
            }
            if !g.neutral {
                let group = self.group(g);
                for (sum, v) in self.goals[group].iter_mut().zip([g.score[0].into(), g.score[1].into(), 1.]) {
                    *sum += v;
                }
            }
        }
    }

    /// One possible truth: strengths drawn within their uncertainty. Clubs of a league share its draw.
    pub fn sample(&self, ids: &[usize; 36], day: i64, rng: &mut Rng) -> Draw {
        let mut draw = |e: Effect| e.mean + rng.normal() * e.variance.sqrt();
        let leagues: Vec<_> = (0..self.leagues.len()).map(|l| draw(self.league(l, day))).collect();
        Draw {
            strength: ids.map(|c| draw(self.club(c, day)) + leagues[self.country[c]]),
            total: ids.map(|c| draw(self.total(c, day))),
            base: [false, true].map(|neutral| self.base(self.leagues.len(), neutral)),
        }
    }
}

pub struct Draw {
    strength: [f64; 36],
    total: [f64; 36],
    base: [[f64; 2]; 2],
}

impl Draw {
    /// `fraction` is the share of a full game, one third for extra time.
    pub fn score(&self, h: usize, a: usize, neutral: bool, fraction: f64, rng: &mut Rng) -> (u8, u8) {
        let [x, y] = rates(self.base[usize::from(neutral)], self.strength[h] - self.strength[a], self.total[h] + self.total[a]);
        crate::sim::draw_score(x * fraction, y * fraction, 0., rng)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(day: i64, clubs: [usize; 2], score: [u8; 2], season: u16) -> Game {
        Game { day, clubs, score, neutral: false, season, round: 0 }
    }

    #[test]
    fn chances_add_up_and_follow_the_goals() {
        for g in [[1.5, 1.2], [0.2, 4.], [9., 0.1]] {
            let p = goal_chances(g);
            assert!((p.iter().sum::<f64>() - 1.).abs() < 1e-9 && p.iter().all(|p| *p >= 0.));
            assert_eq!(p[0] > p[2], g[0] > g[1]);
        }
    }

    #[test]
    fn results_move_clubs_and_between_countries_leagues() {
        let mut r = Ratings::new(&[0, 0, 1, 1], TUNED);
        r.observe_day(&[game(20000, [0, 1], [3, 0], 0)]);
        assert!(r.clubs[0].mean > 0. && r.clubs[1].mean < 0. && r.leagues[0].mean == 0.);
        assert!(r.clubs[0].variance < TUNED.club);
        r.observe_day(&[game(20001, [0, 2], [4, 0], 2025)]);
        assert!(r.leagues[0].mean > 0. && r.leagues[1].mean < 0.);
        // A summer makes a club less certain, a winter does not.
        let [spring, summer] = [20002, 20002 + 330].map(|d| r.club(0, d).variance);
        assert_eq!(spring, r.clubs[0].variance);
        assert!((summer - spring - TUNED.summer).abs() < 1e-12);
    }
}
