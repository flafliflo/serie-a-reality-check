//! Two independent halves of each neighbouring seed pair.
use super::{
    CLUBS, Fixture,
    ratings::{Draw, Ratings, outcome},
    table,
};
use crate::math::Rng;

#[derive(Clone)]
pub struct Leg {
    pub round: usize, // 0 play-offs through 4 final
    pub home: usize,
    pub away: usize,
    pub score: Option<(u8, u8)>,
    pub extra: Option<(u8, u8)>, // cumulative score after 120 minutes
    pub pens: Option<(u8, u8)>,
}

type Slots = [[[usize; 3]; 4]; 2];

fn slots(order: &[usize; CLUBS], bits: u64) -> Slots {
    std::array::from_fn(|side| {
        std::array::from_fn(|g| {
            std::array::from_fn(|j| {
                let base = [2 * g, 14 - 2 * g, 16 + 2 * g][j];
                order[base + (side ^ ((bits >> (3 * g + j)) as usize & 1))]
            })
        })
    })
}

/// Quarter-finals of each half by path. The first path has the return leg at home,
/// and the first of the two games produces the return host of the semi-final.
const QUARTERS: [[usize; 2]; 2] = [[0, 3], [1, 2]];

/// Bracket path of a league rank from 0: path 0 belongs to the clubs ranked 1 and 2, path 3 to 7 and 8.
pub fn path(rank: usize) -> usize {
    match rank / 2 {
        pair @ 0..=3 => pair,
        pair @ 4..=7 => 7 - pair,
        pair => pair - 8,
    }
}

fn allows(s: &Slots, l: &Leg) -> bool {
    let position = |c| {
        s.iter().enumerate().find_map(|(side, half)| {
            half.iter()
                .enumerate()
                .find_map(|(g, group)| group.iter().position(|&x| x == c).map(|j| (side, g, j)))
        })
    };
    let (Some((s1, g1, j1)), Some((s2, g2, j2))) = (position(l.home), position(l.away)) else {
        return false;
    };
    match l.round {
        0 => s1 == s2 && g1 == g2 && j1 + j2 == 3,
        1 => s1 == s2 && g1 == g2 && (j1 == 0) != (j2 == 0),
        2 => s1 == s2 && g1 + g2 == 3,
        3 => s1 == s2 && g1 != g2 && g1 + g2 != 3,
        4 => s1 != s2,
        _ => false,
    }
}

#[derive(Clone)]
pub struct Tally {
    pub points: u32,
    pub places: [u32; 36],
    pub rounds: [u32; 5],
}

impl Default for Tally {
    fn default() -> Self {
        Self {
            points: 0,
            places: [0; 36],
            rounds: [0; 5],
        }
    }
}

struct Cup<'a> {
    draw: &'a Draw,
    rng: &'a mut Rng,
    known: &'a [Leg],
}

impl Cup<'_> {
    /// `i` comes from the better seeded path of the bracket and plays the return leg at home,
    /// whoever holds that position by then (regulations 2026/27, article 19.04).
    fn tie(&mut self, round: usize, i: usize, j: usize) -> usize {
        let legs = self.known;
        let mut actual = legs
            .iter()
            .filter(|l| l.round == round && ((l.home == i && l.away == j) || (l.home == j && l.away == i)));
        // Known legs are chronological, including the actual home designation.
        let first = actual.next();
        let second = actual.next();
        let neutral = round == 4;
        let h = first.map_or(j, |l| l.home);
        let a = if h == i { j } else { i };
        let mut score = |h, a, leg: Option<&Leg>| {
            leg.and_then(|l| l.score)
                .unwrap_or_else(|| self.draw.score(h, a, neutral, 1., self.rng))
        };
        let (x, y) = score(h, a, first);
        let (v, u) = if neutral { (0, 0) } else { score(a, h, second) };
        let mut diff = i16::from(x) + i16::from(u) - i16::from(y) - i16::from(v);
        let last = if neutral { first } else { second };
        if diff == 0 {
            let sign = if neutral { 1 } else { -1 };
            if let Some((l, (p, q))) = last.and_then(|l| Some((l, l.extra?))) {
                let (r, s) = l.score.unwrap();
                diff = sign * (i16::from(p) - i16::from(q) - i16::from(r) + i16::from(s));
            } else if last.is_none_or(|l| l.pens.is_none()) {
                let (p, q) = if neutral {
                    self.draw.score(h, a, true, 1. / 3., self.rng)
                } else {
                    self.draw.score(a, h, false, 1. / 3., self.rng)
                };
                diff = sign * (i16::from(p) - i16::from(q));
            }
            if diff == 0
                && let Some((p, q)) = last.and_then(|l| l.pens)
            {
                diff = sign * (i16::from(p) - i16::from(q));
            }
        }
        if diff > 0 || (diff == 0 && self.rng.uniform() < 0.5) {
            h
        } else {
            a
        }
    }
}

pub struct Simulation {
    pub teams: Vec<Tally>,
    pub outcomes: Vec<[u32; 3]>,
}

pub fn simulate(
    model: &Ratings,
    ids: &[usize; CLUBS],
    day: i64,
    fixtures: &[Fixture],
    known: &[Leg],
    draws: u32,
) -> Result<Simulation, String> {
    let mut valid = vec![];
    if !known.is_empty() {
        if fixtures.iter().any(|f| f.2.is_none()) {
            return Err("knockout draw before league phase completed".into());
        }
        let (_, order) = table(fixtures);
        for bits in 0..4096 {
            let s = slots(&order, bits);
            if known.iter().all(|l| allows(&s, l)) {
                valid.push(s);
            }
        }
        if valid.is_empty() {
            return Err("published knockout fixtures contradict league ranking".into());
        }
    }
    let mut rng = Rng::new(crate::forecast::SEED);
    let mut teams = vec![Tally::default(); CLUBS];
    let mut outcomes = vec![[0; 3]; fixtures.len() + known.len()];
    let mut played = fixtures.to_vec();
    for _ in 0..draws {
        let draw = model.sample(ids, day, &mut rng);
        for (i, &(h, a, s)) in fixtures.iter().enumerate() {
            if s.is_none() {
                let (x, y) = draw.score(h, a, false, 1., &mut rng);
                played[i].2 = Some((x, y));
                outcomes[i][outcome([x, y])] += 1;
            }
        }
        for (i, l) in known.iter().enumerate().filter(|(_, l)| l.score.is_none()) {
            let (x, y) = draw.score(l.home, l.away, l.round == 4, 1., &mut rng);
            outcomes[fixtures.len() + i][outcome([x, y])] += 1;
        }
        let (rows, order) = table(&played);
        for (k, &c) in order.iter().enumerate() {
            teams[c].points += rows[c].points as u32;
            teams[c].places[k] += 1;
        }
        let s = if valid.is_empty() {
            slots(&order, rng.bits())
        } else {
            valid[rng.bits() as usize % valid.len()]
        };
        let mut cup = Cup {
            draw: &draw,
            rng: &mut rng,
            known,
        };
        let mut finalists = [0; 2];
        for (side, half) in s.iter().enumerate() {
            let mut quarters = [0; 4];
            for (g, &[top, seed, other]) in half.iter().enumerate() {
                let w = cup.tie(0, seed, other);
                teams[w].rounds[0] += 1;
                teams[top].rounds[0] += 1;
                quarters[g] = cup.tie(1, top, w);
                teams[quarters[g]].rounds[1] += 1;
            }
            let [a, b] = QUARTERS.map(|[i, j]| cup.tie(2, quarters[i], quarters[j]));
            teams[a].rounds[2] += 1;
            teams[b].rounds[2] += 1;
            finalists[side] = cup.tie(3, a, b);
            teams[finalists[side]].rounds[3] += 1;
        }
        teams[cup.tie(4, finalists[0], finalists[1])].rounds[4] += 1;
    }
    Ok(Simulation { teams, outcomes })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every club beats all clubs with a higher number: the table, the bracket and the title are certain.
    #[test]
    fn known_results_leave_one_winner() {
        let fixtures: Vec<Fixture> = (0..CLUBS)
            .flat_map(|h| (1..=4).map(move |k| (h, (h + k) % CLUBS)))
            .map(|(h, a)| (h, a, Some(if h < a { (2, 0) } else { (0, 2) })))
            .collect();
        let (rows, order) = table(&fixtures);
        assert!(order.windows(2).all(|w| rows[w[0]].points >= rows[w[1]].points));
        let bracket = slots(&order, 0);
        let mut known = vec![];
        let mut tie = |round: usize, i: usize, j: usize| {
            let better = i.min(j);
            let score = |home: usize| Some(if home == better { (1, 0) } else { (0, 1) });
            known.push(Leg { round, home: j, away: i, score: score(j), extra: None, pens: None });
            if round < 4 {
                known.push(Leg { round, home: i, away: j, score: score(i), extra: None, pens: None });
            }
            better
        };
        let finalists = bracket.map(|half| {
            let quarters = half.map(|[top, seed, other]| {
                let w = tie(0, seed, other);
                tie(1, top, w)
            });
            let [a, b] = QUARTERS.map(|[i, j]| tie(2, quarters[i], quarters[j]));
            tie(3, a, b)
        });
        let winner = tie(4, finalists[0], finalists[1]);
        let model = Ratings::new(&[0; CLUBS], super::super::ratings::TUNED);
        let sim = simulate(&model, &std::array::from_fn(|i| i), 20000, &fixtures, &known, 50).unwrap();
        assert_eq!(sim.teams[winner].rounds[4], 50);
        assert_eq!(sim.teams.iter().map(|t| t.rounds[3]).collect::<Vec<_>>().iter().filter(|n| **n == 50).count(), 2);
        // A knockout game that the table rules out is an error.
        let wrong = [Leg { round: 0, home: order[0], away: order[30], score: None, extra: None, pens: None }];
        assert!(simulate(&model, &std::array::from_fn(|i| i), 20000, &fixtures, &wrong, 1).is_err());
    }

    #[test]
    fn draw_respects_every_seed_and_opposite_halves() {
        let order = std::array::from_fn(|i| i);
        let mut opponents = [0u64; 24];
        for bits in 0..4096 {
            let bracket = slots(&order, bits);
            for half in bracket {
                assert!(half[0][0] < 2);
                assert!(QUARTERS.iter().all(|&[i, j]| half[i][0] < 4 && half[j][0] >= 4) && QUARTERS[0][0] == 0);
                for (g, group) in half.iter().enumerate() {
                    assert!(group.iter().all(|&rank| path(rank) == g));
                }
                for (g, [top, seed, other]) in half.into_iter().enumerate() {
                    assert_eq!(top / 2, g);
                    assert_eq!(seed / 2, 7 - g);
                    assert_eq!(other / 2, 8 + g);
                    for (a, b) in [(top, seed), (top, other), (seed, other), (other, seed)] {
                        opponents[a] |= 1 << b;
                    }
                }
            }
        }
        for (i, mask) in opponents.into_iter().enumerate() {
            assert_eq!(mask.count_ones(), if i < 8 { 4 } else { 2 });
        }
    }
}
