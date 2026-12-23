//! League-phase standings. The final fallback is the club's stable index.
use crate::sim::win_points;
use serde::Serialize;
use std::cmp::Reverse;

pub const CLUBS: usize = 36;
pub type Fixture = (usize, usize, Option<(u8, u8)>);

#[derive(Clone, Copy, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub played: i16,
    pub points: i16,
    pub goals: i16,
    pub difference: i16,
    pub away_goals: i16,
    pub wins: i16,
    pub away_wins: i16,
    pub opponents: [i16; 3],
}

impl Row {
    fn add(&mut self, x: u8, y: u8, away: bool) {
        self.played += 1;
        self.points += i16::from(win_points(x, y));
        self.goals += i16::from(x);
        self.difference += i16::from(x) - i16::from(y);
        self.wins += i16::from(x > y);
        if away {
            self.away_goals += i16::from(x);
            self.away_wins += i16::from(x > y);
        }
    }

    fn key(self) -> [i16; 9] {
        [
            self.points,
            self.difference,
            self.goals,
            self.away_goals,
            self.wins,
            self.away_wins,
            self.opponents[0],
            self.opponents[1],
            self.opponents[2],
        ]
    }
}

pub fn table(matches: &[Fixture]) -> ([Row; CLUBS], [usize; CLUBS]) {
    let mut rows = [Row::default(); CLUBS];
    for &(h, a, score) in matches {
        if let Some((x, y)) = score {
            rows[h].add(x, y, false);
            rows[a].add(y, x, true);
        }
    }
    for &(h, a, _) in matches {
        for (i, j) in [(h, a), (a, h)] {
            let opp = rows[j];
            for (sum, value) in rows[i]
                .opponents
                .iter_mut()
                .zip([opp.points, opp.difference, opp.goals])
            {
                *sum += value;
            }
        }
    }
    let mut order = std::array::from_fn(|i| i);
    order.sort_unstable_by_key(|&i| (Reverse(rows[i].key()), i));
    (rows, order)
}

pub mod ratings;
pub mod tournament;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tiebreak_precedes_the_next() {
        let base = Row {
            points: 10,
            difference: 4,
            goals: 7,
            away_goals: 4,
            wins: 3,
            away_wins: 2,
            opponents: [30, 5, 20],
            ..Row::default()
        };
        let mut alternatives = [base; 9];
        alternatives[0].points += 1;
        alternatives[1].difference += 1;
        alternatives[2].goals += 1;
        alternatives[3].away_goals += 1;
        alternatives[4].wins += 1;
        alternatives[5].away_wins += 1;
        for i in 0..3 {
            alternatives[6 + i].opponents[i] += 1;
        }
        assert!(alternatives.windows(2).all(|p| p[0].key() > p[1].key()));
        let (rows, order) = table(&[(0, 1, Some((1, 2))), (0, 2, Some((3, 0))), (1, 3, Some((0, 0)))]);
        assert_eq!(rows[0].opponents, [4, -2, 2]);
        assert_eq!(rows[1].away_wins, 1);
        assert_eq!(rows[1].away_goals, 2);
        assert_eq!(order[0], 1);
        assert_eq!(table(&[]).1, std::array::from_fn(|i| i));
    }
}
