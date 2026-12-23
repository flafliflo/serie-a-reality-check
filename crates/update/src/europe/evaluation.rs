//! How good the chances were: every day is predicted from earlier days only.
use super::*;
use crate::backtest::{losses, quantile};
use model::{
    european::ratings::{TUNED, outcome},
    math::Rng,
};

/// The strengths were tuned on the games from the second to the first of these days. Later games are a test.
const TUNING: [&str; 2] = ["2022-07-01", "2025-07-01"];

struct Prediction {
    game: Game,
    /// Base rates, Elo and our model.
    chances: [[f64; 3]; 3],
}

impl Prediction {
    fn loss(&self, model: usize) -> [f64; 3] {
        losses(&self.chances[model], outcome(self.game.score))
    }
}

/// Elo with goal margins and a rating for each league, tuned on the same games. Only for comparison.
struct Elo<'a> {
    country: &'a [usize],
    clubs: Vec<f64>,
    leagues: Vec<f64>,
}

impl Elo<'_> {
    const STEP: f64 = 0.16;
    const MARGIN: f64 = 0.378;
    const HOME: f64 = 0.48;
    const LEAGUE: f64 = 0.413;

    fn predict(&self, g: &Game) -> [f64; 3] {
        let of = |c: usize| self.clubs[c] + self.leagues[self.country[c]];
        let ratio = (of(g.clubs[0]) - of(g.clubs[1]) + if g.neutral { 0. } else { Self::HOME }).exp();
        let w = [ratio, 0.63 * ratio.sqrt(), 1.];
        w.map(|v| v / w.iter().sum::<f64>())
    }

    fn observe(&mut self, g: &Game, p: [f64; 3]) {
        let margin = f64::from(g.score[0].abs_diff(g.score[1]).saturating_sub(1)).sqrt();
        let step = Self::STEP * (1. + Self::MARGIN * margin) * ([1., 0.5, 0.][outcome(g.score)] - p[0] - 0.5 * p[1]);
        let [ch, ca] = g.clubs.map(|c| self.country[c]);
        for (c, sign) in g.clubs.into_iter().zip([1., -1.]) {
            self.clubs[c] += sign * step;
            if ch != ca {
                self.leagues[self.country[c]] += sign * step * Self::LEAGUE;
            }
        }
    }
}

fn walk(data: &Dataset, config: Config) -> Vec<Prediction> {
    let mut model = Ratings::new(&data.countries, config);
    let mut elo = Elo { country: &data.countries, clubs: vec![0.; data.countries.len()], leagues: vec![0.; data.associations.len()] };
    let mut counts = [[45., 25., 30.]; 2];
    let mut out = Vec::with_capacity(data.games.len());
    for day in data.games.chunk_by(|a, b| a.day == b.day) {
        let first = out.len();
        for g in day {
            let c = counts[usize::from(g.season > 0)];
            out.push(Prediction { game: *g, chances: [c.map(|n| n / c.iter().sum::<f64>()), elo.predict(g), model.predict(g)] });
        }
        for p in &out[first..] {
            elo.observe(&p.game, p.chances[1]);
            counts[usize::from(p.game.season > 0)][outcome(p.game.score)] += 1.;
        }
        model.observe_day(day);
    }
    out
}

fn mean(rows: &[&Prediction], model: usize) -> [f64; 3] {
    let mut sum = [0.; 3];
    for r in rows {
        for (s, x) in sum.iter_mut().zip(r.loss(model)) {
            *s += x;
        }
    }
    sum.map(|s| s / rows.len() as f64)
}

fn metrics([log, rps, brier]: [f64; 3]) -> Value {
    json!({"logLoss":log,"rps":rps,"brier":brier})
}

/// Predicted chance, share that came true and number, in steps of ten per cent.
fn calibration(rows: &[&Prediction]) -> Vec<(f64, f64, u32)> {
    let mut bins = [(0., 0., 0); 10];
    for r in rows {
        for (i, p) in r.chances[2].into_iter().enumerate() {
            let b = &mut bins[((p * 10.) as usize).min(9)];
            *b = (b.0 + p, b.1 + f64::from(outcome(r.game.score) == i), b.2 + 1);
        }
    }
    bins.into_iter().filter(|b| b.2 > 0).map(|(p, y, n)| (p / f64::from(n), y / f64::from(n), n)).collect()
}

/// Losses with an interval of the advantage over Elo from redrawing whole match days.
fn report(rows: &[&Prediction]) -> Value {
    let mut groups = BTreeMap::new();
    for row in rows {
        let (n, d) = groups.entry((row.game.season, row.game.round, if row.game.round == 0 { row.game.day } else { 0 })).or_insert((0, [0.; 3]));
        *n += 1;
        let (ours, elo) = (row.loss(2), row.loss(1));
        for i in 0..3 {
            d[i] += ours[i] - elo[i];
        }
    }
    let groups: Vec<_> = groups.into_values().collect();
    let mut rng = Rng::new(SEED);
    let mut samples = [vec![], vec![], vec![]];
    for _ in 0..5000 {
        let (mut n, mut sum) = (0, [0.; 3]);
        for _ in &groups {
            let (k, d) = groups[rng.bits() as usize % groups.len()];
            n += k;
            for (s, x) in sum.iter_mut().zip(d) {
                *s += x;
            }
        }
        for (s, x) in samples.iter_mut().zip(sum) {
            s.push(x / f64::from(n));
        }
    }
    let [log, rps, brier] = samples.map(|mut s| [quantile(&mut s, 0.025), quantile(&mut s, 0.975)]);
    json!({"matches":rows.len(),"base":metrics(mean(rows,0)),"elo":metrics(mean(rows,1)),"goal":metrics(mean(rows,2)),
        "goalMinusElo95":{"logLoss":log,"rps":rps,"brier":brier},"calibration":calibration(rows)})
}

fn tuning(rows: &[Prediction], european: bool) -> Vec<&Prediction> {
    let [from, to] = TUNING.map(day_number);
    rows.iter().filter(|r| (from..to).contains(&r.game.day) && (r.game.season > 0) == european).collect()
}

pub fn evaluate(data: &Dataset) -> Result<Value> {
    let rows = walk(data, TUNED);
    let season = |year| rows.iter().filter(|r| r.game.season == year).collect::<Vec<_>>();
    let parts = [tuning(&rows, false), tuning(&rows, true), season(2025), season(2026)];
    if parts.iter().any(|p| p.is_empty()) {
        return Err("empty backtest period".into());
    }
    let [domestic, european, last, current] = parts.map(|p| report(&p));
    Ok(json!({"selection":"Lowest mean of the domestic and the European log loss of the tuning games, each day predicted from earlier days. The simplest model without a measurably better one was kept. The seasons 2025/26 and 2026/27 took no part.",
        "strengths":{"club":TUNED.club,"summer":TUNED.summer,"league":TUNED.league,"leagueYear":TUNED.league_year,"goalsYear":TUNED.goals_year},
        "interval":"Paired percentile bootstrap, 5000 draws of whole matchdays (first and second legs in separate matchdays)",
        "tuning":{"from":TUNING[0],"untilExclusive":TUNING[1],"domestic":domestic,"european":european},
        "2025-26":last,"2026-27":current}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn later_results_and_same_day_results_cannot_change_a_prediction() {
        let mut data = Dataset { countries: vec![0, 1], associations: [("a".into(), 0), ("b".into(), 1)].into(), ..Dataset::default() };
        let g = Game { day: 20000, clubs: [0, 1], score: [2, 0], neutral: false, season: 2025, round: 1 };
        data.games = [0, 1, 1, 2].map(|d| Game { day: g.day + d, ..g }).into();
        let before = walk(&data, TUNED);
        data.games[1].score = [0, 8];
        data.games[3].score = [8, 0];
        let after = walk(&data, TUNED);
        for i in [0, 1, 2] {
            assert_eq!(before[i].chances, after[i].chances);
        }
        assert_ne!(before[3].chances, after[3].chances);
    }

    /// Finds the constants of `TUNED` again: one after the other, by smaller and smaller factors, so there is no edge.
    #[test]
    #[ignore = "takes a while; run it when the history changes"]
    fn tune() {
        super::super::tests::at_the_root();
        let mut data = Dataset::default();
        domestic(&mut data, &mut Sources { web: Web::new(), cache: None, entries: vec![] }, false).unwrap();
        data.games.retain(|g| g.day < day_number(TUNING[1]));
        data.games.sort_by_key(|g| g.day);
        let loss = |c: Config| {
            let rows = walk(&data, c);
            [false, true].map(|european| mean(&tuning(&rows, european), 2)[0]).iter().sum::<f64>() / 2.
        };
        let fields: [fn(&mut Config) -> &mut f64; 5] =
            [|c| &mut c.club, |c| &mut c.summer, |c| &mut c.league, |c| &mut c.league_year, |c| &mut c.goals_year];
        let mut best = Config { club: 0.08, summer: 0.01, league: 0.1, league_year: 0.01, goals_year: 0.004 };
        let mut lowest = loss(best);
        for factor in [2.5, 1.6, 1.25, 1.1, 1.05] {
            loop {
                let before = lowest;
                for field in fields {
                    for k in [factor, 1. / factor] {
                        let mut next = best;
                        *field(&mut next) *= k;
                        let l = loss(next);
                        if l < lowest - 1e-7 {
                            (best, lowest) = (next, l);
                            break;
                        }
                    }
                }
                if lowest == before {
                    break;
                }
            }
        }
        println!("{lowest:.6} {best:?}\npublished {:.6}", loss(TUNED));
        assert!(loss(TUNED) < lowest + 1e-4);
    }
}
