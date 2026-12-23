//! Scoring rates per appearance: position average, then last season, then this one.
use crate::math::{gamma_quantile, ln_gamma, minimise, nbinom_at_least, round};
use crate::{rules::Rules, types::*};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use unicode_normalization::UnicodeNormalization;

/// Assumed worth of a goal in the second division. We could not measure it.
const SECOND_TIER: f64 = 0.70;

/// Name without a trailing disambiguation such as "(footballer)".
pub fn plain(name: &str) -> &str {
    match name.rfind(" (") {
        Some(i) if name.ends_with(')') && !name[i + 2..name.len() - 1].contains(['(', ')']) => name[..i].trim(),
        _ => name.trim(),
    }
}

/// Letters and digits only, without accents or case.
pub fn key(name: &str) -> String {
    name.to_lowercase().replace('ß', "ss").nfkd().filter(|c| c.is_alphanumeric()).collect()
}

fn id_name(id: &str) -> String {
    id.split_once(':').map_or("", |p| p.1).replace('_', " ")
}

fn priors(data: &Players, rules: &Rules) -> Map<PositionPrior> {
    let current: HashMap<String, &str> = data.players.iter().filter_map(|p| Some((id_name(&p.id), p.position.as_deref()?))).collect();
    let mut pooled: BTreeMap<&str, (u32, u32, Option<&str>)> = BTreeMap::new();
    for row in data.prior_pages.values().filter(|p| p.competition == rules.name).flat_map(|p| &p.rows) {
        let Some(apps) = row.apps.filter(|a| *a > 0) else { continue };
        let total = pooled.entry(&row.target).or_default();
        total.0 += row.goals.unwrap_or(0);
        total.1 += apps;
        total.2 = row.position.as_deref().or(total.2).or_else(|| current.get(&row.target).copied());
    }
    let mut groups: Map<Vec<(f64, f64)>> = Map::new();
    for (goals, apps, position) in pooled.into_values().filter(|p| p.2 != Some("GK")) {
        for name in ["outfield"].into_iter().chain(position) {
            groups.entry(name.into()).or_default().push((goals.into(), apps.into()));
        }
    }
    groups.into_iter().map(|(name, rows)| {
        let mean = rows.iter().map(|r| r.0).sum::<f64>() / rows.iter().map(|r| r.1).sum::<f64>();
        // How many appearances the average is worth: the value under which these players look most likely.
        let loss = |log_strength: f64| {
            let beta = log_strength.exp();
            let shape = beta * mean;
            -rows.iter().map(|(g, a)| ln_gamma(g + shape) - ln_gamma(shape) + shape * (beta / (beta + a)).ln() + g * (a / (beta + a)).ln()).sum::<f64>()
        };
        let strength = minimise(loss, 0.1f64.ln(), 1e4f64.ln()).exp();
        (name, PositionPrior { mean, strength, players: rows.len() })
    }).collect()
}

pub fn preseason(prior: &PositionPrior, last: Option<&LastSeason>, rules: &Rules) -> (f64, f64) {
    let mut shape = prior.mean * prior.strength;
    let mut beta = prior.strength;
    if let Some(last) = last {
        beta += f64::from(last.apps);
        shape += f64::from(last.goals) * if last.competition != rules.name { SECOND_TIER } else { 1. };
    }
    (shape, beta)
}

/// Inclusive predictive tails at the given exposure.
pub fn tails(goals: u32, shape: f64, beta: f64, apps: f64) -> (f64, f64) {
    let p = beta / (beta + apps);
    (nbinom_at_least(goals, shape, p), 1. - nbinom_at_least(goals.saturating_add(1), shape, p))
}

fn confidence(apps: u32, cv: f64) -> Confidence {
    if apps >= 12 && cv <= 0.35 {
        Confidence::High
    } else if apps >= 5 && cv <= 0.70 {
        Confidence::Medium
    } else {
        Confidence::Low
    }
}

/// `defence_cv` is how uncertain each club's defence is. It stands in for the goalkeeper's own rating.
pub fn project(data: &Players, season: &Season, pairs: &Map<Map<Pair>>, defence_cv: &Map<f64>, rules: &Rules) -> Projections {
    let groups = priors(data, rules);
    let means: Map<f64> = pairs.iter().map(|(t, own)| {
        let rates: Vec<f64> = own.iter().flat_map(|(o, p)| [p.exp_home, pairs[o][t].exp_away]).collect();
        (t.clone(), rates.iter().sum::<f64>() / rates.len() as f64)
    }).collect();
    let mut lookup: HashMap<(&str, String), BTreeSet<&str>> = HashMap::new();
    let mut players = Map::new();
    let blank = Projection { unavailable: None, basis: None, confidence: None, rates: None };
    for p in &data.players {
        let team = p.team_id.as_str();
        for alias in [&id_name(&p.id), &p.name, p.squad_target.as_ref().unwrap_or(&p.name)] {
            lookup.entry((team, key(alias))).or_default().insert(&p.id);
        }
        let (Some(apps), Some(goals)) = (p.apps, p.goals) else {
            players.insert(p.id.clone(), Projection { unavailable: Some("Missing or ambiguous league statistics".into()), ..blank.clone() });
            continue;
        };
        if p.position.as_deref() == Some("GK") {
            let cv = defence_cv.get(team).copied().unwrap_or(f64::INFINITY);
            players.insert(p.id.clone(), Projection { basis: Some("goalkeeper".into()), confidence: Some(confidence(apps, cv)), ..blank.clone() });
            continue;
        }
        let basis = p.position.as_deref().filter(|b| groups.contains_key(*b)).unwrap_or("outfield");
        let prior = &groups[basis];
        let (mut shape, mut beta) = preseason(prior, p.last_season.as_ref(), rules);
        let before = shape / beta;
        let (a, g) = (f64::from(apps), f64::from(goals));
        let expected = before * a;
        let (tail, lower) = tails(goals, shape, beta, a);
        shape += g;
        beta += a;
        players.insert(p.id.clone(), Projection {
            basis: Some(basis.into()),
            confidence: Some(confidence(apps, 1. / shape.sqrt())),
            rates: Some(Rates {
                preseason_rate: round(before, 7),
                current_rate: round(shape / beta, 7),
                rate_low: round(gamma_quantile(shape, 0.1) / beta, 7),
                rate_high: round(gamma_quantile(shape, 0.9) / beta, 7),
                shape: round(shape, 7),
                expected_goals: round(expected, 4),
                diff: round(g - expected, 4),
                tail_probability: round(tail, 7),
                lower_tail_probability: Some(round(lower, 7)),
                earlier_record: None,
                team_mean_lambda: round(means[team], 7),
            }),
            ..blank.clone()
        });
    }
    let mut head_to_head: Map<Map<u32>> = Map::new();
    let mut unmatched_scorers = vec![];
    for m in &season.matches {
        let Some(s) = &m.scorers else { continue };
        for (team, opponent, events) in [(&m.home, &m.away, &s.home), (&m.away, &m.home, &s.away)] {
            for e in events.iter().filter(|e| e.kind != "ownGoal") {
                let find = |name: &str| lookup.get(&(team.as_str(), key(name)));
                match find(&e.player).or_else(|| find(plain(&e.player))) {
                    Some(ids) if ids.len() == 1 => {
                        let id = ids.iter().next().expect("one player");
                        *head_to_head.entry(id.to_string()).or_default().entry(opponent.clone()).or_default() += 1;
                    }
                    _ => unmatched_scorers.push(Unmatched { id: m.id.clone(), team: team.clone(), player: e.player.clone(), minute: e.minute.clone() }),
                }
            }
        }
    }
    Projections { players, head_to_head, unmatched_scorers, position_priors: groups }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inclusive_tails() {
        assert_eq!(tails(2, 1., 1., 1.), (0.25, 0.875));
        assert_eq!(tails(0, 2., 1., 0.), (1., 1.));
    }

    #[test]
    fn names() {
        assert_eq!(plain("Fabio Rossi (calciatore 1999)"), "Fabio Rossi");
        assert_eq!(plain("Pedro"), "Pedro");
        assert_eq!(key("Nikola Krstović"), key("NIKOLA KRSTOVIC"));
    }

    #[test]
    fn a_single_goal_does_not_make_a_star() {
        let rows = [1, 2, 4, 6].iter().enumerate().map(|(i, g)| PriorRow { target: i.to_string(), position: Some("FW".into()), apps: Some(20), goals: Some(*g) }).collect();
        let player = Player { id: "A:Alice".into(), name: "Alice".into(), team_id: "A".into(), position: Some("FW".into()), left_club: false, apps: Some(1), goals: Some(1), conceded: None, yellow: None, last_season: None, squad_target: None };
        let data = Players { players: vec![player], prior_pages: [("A".into(), PriorPage { competition: "Serie A".into(), rows })].into() };
        let pair = Pair { p_home: 0.5, p_draw: 0.3, p_away: 0.2, exp_home: 1.5, exp_away: 1.1, cs_home: 0.3, cs_away: 0.2 };
        let pairs: Map<Map<Pair>> = [("A".into(), [("B".into(), pair.clone())].into()), ("B".into(), [("A".into(), pair)].into())].into();
        let season = Season { season: String::new(), teams: vec![], matches: vec![] };
        let out = project(&data, &season, &pairs, &Map::new(), &crate::rules::SERIE_A);
        let rate = out.players["A:Alice"].rates.as_ref().unwrap().current_rate;
        assert!(rate > 0. && rate < 0.5, "{rate}");
    }
}
