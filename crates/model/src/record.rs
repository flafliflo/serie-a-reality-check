//! How the model has done so far: what it said before each played game against what happened.
use crate::site::SiteMatch;
use std::cmp::Ordering;

/// From this day on a call is the forecast that was on the site before the game. Earlier ones were worked out later.
pub const PUBLISHED_SINCE: &str = "2026-12-24";

/// Position of the result among the chances: home win, draw, away win.
pub fn outcome((x, y): (u8, u8)) -> usize {
    match x.cmp(&y) { Ordering::Greater => 0, Ordering::Equal => 1, Ordering::Less => 2 }
}

/// The chance the model gave the result that came true.
pub fn given(m: &SiteMatch) -> Option<f64> {
    Some(m.before?[outcome(m.score?)])
}

/// Whether the result the model held most likely before the game came true.
pub fn right(m: &SiteMatch) -> Option<bool> {
    let came = given(m)?;
    Some(m.before?.iter().all(|p| *p <= came))
}

/// Right calls and games with a call.
pub fn calls<'a>(games: impl Iterator<Item = &'a SiteMatch>) -> (usize, usize) {
    games.filter_map(right).fold((0, 0), |(hits, n), r| (hits + usize::from(r), n + 1))
}

/// The local record for one league and season. Values follow the order in `outcome`.
pub type Tips = std::collections::BTreeMap<String, u8>;

pub fn read_tips(text: &str, games: &[SiteMatch]) -> Tips {
    let mut tips = serde_json::from_str::<Tips>(text).unwrap_or_default();
    tips.retain(|id, tip| *tip < 3 && games.iter().any(|m| m.id == *id));
    tips
}

pub fn write_tips(tips: &Tips) -> String {
    serde_json::to_string(tips).unwrap_or_default()
}

pub fn tip_record(tips: &Tips, games: &[SiteMatch]) -> (usize, usize, usize) {
    games.iter().filter_map(|m| Some((usize::from(*tips.get(&m.id)?) == outcome(m.score?), right(m)?)))
        .fold((0, 0, 0), |(you, model, n), (a, b)| (you + usize::from(a), model + usize::from(b), n + 1))
}

/// How often it would have been right to always name the home side, in the same games.
pub fn home_wins<'a>(games: impl Iterator<Item = &'a SiteMatch>) -> usize {
    games.filter(|m| m.before.is_some() && m.score.is_some_and(|s| outcome(s) == 0)).count()
}

/// All statements of a similar chance together.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Group {
    pub n: usize,
    /// Average chance the model stated.
    pub said: f64,
    /// Share that came true.
    pub came: f64,
}

/// Where a new group begins.
pub const STEPS: [f64; 3] = [0.2, 0.4, 0.6];

/// Every game makes three statements: home win, draw and away win.
pub fn calibration<'a>(games: impl Iterator<Item = &'a SiteMatch>) -> [Group; 4] {
    let mut out = [Group::default(); 4];
    for (chances, score) in games.filter_map(|m| Some((m.before?, m.score?))) {
        for (k, p) in chances.into_iter().enumerate() {
            let g = &mut out[STEPS.iter().filter(|s| p >= **s).count()];
            g.n += 1;
            g.said += p;
            g.came += f64::from(k == outcome(score));
        }
    }
    out.map(|g| if g.n == 0 { g } else { Group { n: g.n, said: g.said / g.n as f64, came: g.came / g.n as f64 } })
}

/// Games whose result the model held least likely, newest first where the chance is the same.
pub fn misses<'a>(games: impl Iterator<Item = &'a SiteMatch>, most: usize) -> Vec<(&'a SiteMatch, f64)> {
    let mut all: Vec<_> = games.filter_map(|m| Some((m, given(m)?))).collect();
    all.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| b.0.date.cmp(&a.0.date)).then_with(|| a.0.id.cmp(&b.0.id)));
    all.truncate(most);
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(id: &str, date: &str, score: Option<(u8, u8)>, before: Option<[f64; 3]>) -> SiteMatch {
        SiteMatch { id: id.into(), matchday: 1, date: date.into(), home: "A".into(), away: "B".into(), score, before, video: None, watch: None, kickoff: None, figures: Default::default(), goals: vec![] }
    }

    #[test]
    fn tips_round_trip_and_only_comparable_games_count() {
        let list = [game("a", "", Some((0, 0)), Some([0.4, 0.4, 0.2])), game("b", "", Some((1, 0)), None)];
        let tips = read_tips(r#"{"a":1,"b":0,"missing":2}"#, &list);
        assert_eq!(tips.len(), 2);
        assert_eq!(read_tips(&write_tips(&tips), &list), tips);
        assert_eq!(tip_record(&tips, &list), (1, 1, 1));
        assert!(read_tips("{", &list).is_empty());
        assert!(read_tips(r#"{"a":3}"#, &list).is_empty());
    }

    #[test]
    fn counts_the_likeliest_result() {
        let list = [
            game("a", "1", Some((2, 0)), Some([0.5, 0.3, 0.2])),
            game("b", "1", Some((0, 1)), Some([0.5, 0.3, 0.2])),
            // Two results equally likely: either of them counts.
            game("c", "1", Some((1, 1)), Some([0.4, 0.4, 0.2])),
            game("d", "1", Some((1, 0)), None),
            game("e", "1", None, Some([0.5, 0.3, 0.2])),
        ];
        assert_eq!(calls(list.iter()), (2, 3));
        assert_eq!(home_wins(list.iter()), 1);
        assert_eq!((right(&list[3]), right(&list[4])), (None, None));
        assert_eq!(calls([].iter()), (0, 0));
    }

    #[test]
    fn groups_begin_at_their_lower_end() {
        assert_eq!(calibration([].iter()), [Group::default(); 4]);
        let list = [game("a", "1", Some((1, 0)), Some([0.6, 0.2, 0.2])), game("b", "1", Some((0, 0)), Some([0.4, 0.45, 0.15]))];
        let g = calibration(list.iter());
        assert_eq!(g.map(|g| g.n), [1, 2, 2, 1]);
        assert_eq!(g.map(|g| g.came), [0., 0., 0.5, 1.]);
        assert!((g[2].said - 0.425).abs() < 1e-12 && (g[3].said - 0.6).abs() < 1e-12);
    }

    #[test]
    fn the_least_likely_results_come_first() {
        let p = Some([0.7, 0.2, 0.1]);
        let list = [game("a", "2026-09-01", Some((0, 1)), p), game("b", "2026-10-01", Some((0, 2)), p), game("c", "2026-11-01", Some((1, 1)), p), game("d", "2026-12-01", Some((3, 0)), p)];
        let ids: Vec<_> = misses(list.iter(), 3).into_iter().map(|(m, p)| (m.id.as_str(), p)).collect();
        assert_eq!(ids, [("b", 0.1), ("a", 0.1), ("c", 0.2)]);
    }
}
