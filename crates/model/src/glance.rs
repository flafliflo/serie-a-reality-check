//! A competition in a few numbers: its table, the clubs that surprise and the game to watch.
use crate::address::Slugs;
use crate::rules::{self, Rules};
use crate::site::{Glance, NextGame, Place, Site, SiteMatch};
use crate::types::Fixture;
use std::cmp::Ordering;

const DERBIES: [(&str, &str, &str); 17] = [
    ("INT", "MIL", "Derby della Madonnina"), ("LAZ", "ROM", "Derby della Capitale"), ("JUV", "TOR", "Derby della Mole"),
    ("INT", "JUV", "Derby d\u{2019}Italia"), ("BOL", "FIO", "Derby dell\u{2019}Appennino"), ("NAP", "ROM", "Derby del Sole"),
    ("ARS", "TOT", "North London derby"), ("EVE", "LIV", "Merseyside derby"), ("MCI", "MUN", "Manchester derby"), ("LIV", "MUN", "North West derby"),
    ("NEW", "SUN", "Tyne\u{2013}Wear derby"), ("CHE", "FUL", "West London derby"), ("BHA", "CRY", "M23 derby"),
    ("BVB", "S04", "Revierderby"), ("BVB", "FCB", "Der Klassiker"), ("HSV", "SVW", "Nordderby"), ("BMG", "KOE", "Rheinderby"),
];

/// Are these the same two clubs, whoever plays at home?
pub fn same(m: (&str, &str), a: &str, b: &str) -> bool {
    m == (a, b) || m == (b, a)
}

pub fn derby(m: &SiteMatch) -> Option<&'static str> {
    DERBIES.iter().find(|d| same((d.0, d.1), &m.home, &m.away)).map(|d| d.2)
}

pub struct Row<'a> {
    pub id: &'a str,
    pub points: u32,
    pub wins: u32,
    pub draws: u32,
    pub losses: u32,
    pub gf: u32,
    pub ga: u32,
}

impl Row<'_> {
    pub fn played(&self) -> u32 {
        self.wins + self.draws + self.losses
    }
}

/// Order by points, goal difference and goals scored.
pub fn table(site: &Site, matchday: usize) -> Vec<Row<'_>> {
    let mut rows: Vec<Row> = site.teams.iter().map(|t| Row { id: &t.id, points: 0, wins: 0, draws: 0, losses: 0, gf: 0, ga: 0 }).collect();
    for m in site.matches.iter().filter(|m| m.matchday <= matchday) {
        let Some((x, y)) = m.score else { continue };
        for (id, f, a) in [(&m.home, x, y), (&m.away, y, x)] {
            let r = rows.iter_mut().find(|r| r.id == id).expect("a club of the season");
            r.points += u32::from(crate::sim::win_points(f, a));
            *match f.cmp(&a) { Ordering::Greater => &mut r.wins, Ordering::Equal => &mut r.draws, Ordering::Less => &mut r.losses } += 1;
            r.gf += u32::from(f);
            r.ga += u32::from(a);
        }
    }
    rows.sort_by_key(|r| (std::cmp::Reverse((r.points, r.gf as i32 - r.ga as i32, r.gf)), r.id));
    rows
}

/// Clubs in the order predicted for August.
pub fn predicted(site: &Site) -> Vec<&str> {
    let mut v: Vec<&str> = site.teams.iter().map(|t| t.id.as_str()).collect();
    v.sort_by_key(|id| site.forecast.performance[*id].preseason_rank);
    v
}

/// Clubs ordered by points against the prediction, best first.
pub fn by_performance(site: &Site) -> Vec<&str> {
    let of = |id: &str| site.forecast.performance[id].diff;
    let mut v: Vec<_> = site.forecast.performance.keys().map(String::as_str).collect();
    v.sort_by(|a, b| of(b).total_cmp(&of(a)));
    v
}

/// Clubs by their chance of the title, best first.
pub fn by_title(site: &Site) -> Vec<&str> {
    let of = |id: &str| site.forecast.current.teams[id].title;
    let mut v: Vec<_> = site.forecast.current.teams.keys().map(String::as_str).collect();
    v.sort_by(|a, b| of(b).total_cmp(&of(a)));
    v
}

/// Games of the next matchday, soonest first.
pub fn next_round(site: &Site) -> Vec<&SiteMatch> {
    let mut v: Vec<_> = site.matches.iter().filter(|m| m.score.is_none()).collect();
    v.sort_by_key(|m| (&m.date, m.matchday, &m.id));
    let round = v.first().map(|m| m.matchday);
    v.retain(|m| Some(m.matchday) == round);
    v
}

/// Strength of a pairing from 0 to 1. The weaker side counts double.
pub fn quality(site: &Site, rules: &Rules, m: &SiteMatch) -> f64 {
    // Points as in a season of 38 games.
    let full = 38. / rules.matchdays() as f64;
    let q = |id: &str| ((site.forecast.current.teams[id].exp_points * full - 30.) / 50.).clamp(0., 1.);
    let (a, b) = (q(&m.home), q(&m.away));
    (a + b + a.min(b)) / 3.
}

/// Anticipation from 0 to 10: strong clubs, an open result and a derby raise it.
pub fn hype(site: &Site, rules: &Rules, m: &SiteMatch, f: Option<&Fixture>) -> f64 {
    let open = f.map_or(0.5, |f| 1. - (f.p_home - f.p_away).abs());
    (6. * quality(site, rules, m) + 4. * open + if derby(m).is_some() { 1. } else { 0. }).min(10.)
}

fn open_chance(current: [f64; 3], previous: Option<[f64; 3]>) -> (crate::site::ClubChance, f64, Option<f64>) {
    use crate::site::ClubChance::*;
    let uncertainty = |p: f64| p * (1. - p);
    let mut best = 0;
    for i in 1..3 {
        if uncertainty(current[i]) > uncertainty(current[best]) { best = i; }
    }
    let p = current[best];
    ([Title, TopFour, Relegation][best], p, previous.map(|old| (p - old[best]) * 100.))
}

fn club_updates(site: &Site, slugs: &Slugs, rows: &[Row]) -> crate::types::Map<crate::site::ClubUpdate> {
    use crate::site::{ClubGame, ClubUpdate};
    let previous = site.forecast.snapshots.iter().find(|s| s.matchday.checked_add(1) == Some(site.forecast.matchday));
    rows.iter().filter_map(|r| {
        let t = site.forecast.current.teams.get(r.id)?;
        let old = previous.and_then(|s| s.teams.get(r.id)).map(|t| [t.title, t.top4, t.relegation]);
        let (chance, probability, change) = open_chance([t.title, t.top4, t.relegation], old);
        let next = site.matches.iter().filter(|m| m.score.is_none() && (m.home == r.id || m.away == r.id))
            .min_by_key(|m| (&m.date, &m.kickoff, &m.id)).and_then(|m| {
                let f = site.forecast.fixtures.iter().find(|f| f.id == m.id)?;
                let (opponent, win) = if m.home == r.id { (&m.away, f.p_home) } else { (&m.home, f.p_away) };
                Some(ClubGame { opponent: opponent.clone(), slug: slugs.of(&m.id).into(), date: m.date.clone(), win })
            });
        Some((r.id.into(), ClubUpdate { points: r.points, chance, probability, change, next }))
    }).collect()
}

pub fn glance(site: &Site, slugs: &Slugs) -> Option<Glance> {
    let rules = rules::by_id(&site.competition)?;
    let place = |id: &str, value: f64| {
        let t = site.teams.iter().find(|t| t.id == id)?;
        Some(Place { id: t.id.clone(), name: t.name.clone(), slug: slugs.of(id).into(), colors: t.colors.clone(), value })
    };
    let now = table(site, site.forecast.matchday);
    let fixture = |m: &SiteMatch| site.forecast.fixtures.iter().find(|f| f.id == m.id);
    let score = |m: &SiteMatch| hype(site, rules, m, fixture(m));
    let next = next_round(site).into_iter().max_by(|a, b| score(a).total_cmp(&score(b))).and_then(|m| {
        let f = fixture(m)?;
        Some(NextGame { slug: slugs.of(&m.id).into(), date: m.date.clone(), home: place(&m.home, f.p_home)?, away: place(&m.away, f.p_away)?, draw: f.p_draw })
    });
    let (favourite, surprise) = (*by_title(site).first()?, *by_performance(site).first()?);
    Some(Glance {
        league: site.competition.clone(),
        season: site.season.clone(),
        updated: site.updated.clone(),
        matchday: site.forecast.matchday,
        clubs: predicted(site).into_iter().filter_map(|id| place(id, 1. + now.iter().position(|r| r.id == id)? as f64)).collect(),
        leader: place(now.first()?.id, now.first()?.points.into())?,
        favourite: place(favourite, site.forecast.current.teams[favourite].title)?,
        surprise: place(surprise, site.forecast.performance[surprise].diff)?,
        titles: by_title(site).into_iter().map(|id| (id.to_string(), site.forecast.current.teams[id].title)).filter(|t| t.1 >= 0.005).collect(),
        draws: site.forecast.draws,
        record: Some(crate::record::calls(site.matches.iter())).filter(|r| r.1 > 0),
        club_updates: club_updates(site, slugs, &now),
        next,
        home_games: crate::site::latest_home_games(site.matches.iter().filter(|m| m.score.is_some()).map(|m| (m.home.as_str(), m.date.as_str(), slugs.of(&m.id)))),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn most_open_chance_uses_the_same_previous_metric() {
        use crate::site::ClubChance::*;
        assert_eq!(open_chance([0., 0.25, 0.5], Some([0., 0.5, 0.25])), (Relegation, 0.5, Some(25.)));
        assert_eq!(open_chance([0.5, 0.75, 0.], None), (Title, 0.5, None));
    }

    #[test]
    fn a_pairing_is_the_same_both_ways() {
        assert!(same(("INT", "MIL"), "MIL", "INT") && same(("INT", "MIL"), "INT", "MIL") && !same(("INT", "MIL"), "INT", "JUV"));
    }
}
