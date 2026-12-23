//! League-wide findings, independent of the browser and its language.
use model::{notable::{flags, Kind, Observation}, players::{key, plain}, site::{GoalKind, Site, SitePlayer}, types::LastSeason};
use std::collections::{BTreeMap, BTreeSet};

pub enum Reason<'a> {
    Forecast { goals: u32, expected: f64, tentative: bool, drought: Option<usize>, last: Option<&'a LastSeason> },
    Earlier { before: f64, here: f64, rank: Option<(&'static str,usize)> },
}

pub struct Finding<'a> {
    pub player: &'a SitePlayer,
    pub kind: Kind,
    pub strength: f64,
    pub reason: Reason<'a>,
}

/// Total and number of games of every club for one figure.
type Totals<'a> = BTreeMap<&'a str, (f64, u32)>;

fn totals(site: &Site) -> Vec<(&'static str, Totals<'_>)> {
    ["shots", "possession", "corners", "goals"].into_iter().filter_map(|metric| {
        let mut totals = Totals::new();
        for m in &site.matches {
            let Some((h, a)) = m.score else { continue };
            let values = if metric == "goals" { Some((f64::from(h), f64::from(a))) } else { m.figures.get(metric).copied() };
            if let Some((h, a)) = values {
                for (club, v) in [(&m.home, h), (&m.away, a)] {
                    let entry = totals.entry(club).or_default();
                    entry.0 += v;
                    entry.1 += 1;
                }
            }
        }
        (totals.len() == site.teams.len()).then_some((metric, totals))
    }).collect()
}

fn style(totals: &[(&'static str, Totals)], team: &str) -> Option<(&'static str, usize)> {
    let mut worst = None;
    for (metric, totals) in totals {
        let Some(&(sum, n)) = totals.get(team) else { continue };
        let rank = 1 + totals.values().filter(|(s, k)| s / f64::from(*k) > sum / f64::from(n)).count();
        // Only the lowest third of the league counts as little.
        if rank * 3 > totals.len() * 2 && worst.is_none_or(|(_, r)| rank > r) { worst = Some((*metric, rank)); }
    }
    worst
}

/// Goals of the season by club and scorer: how many, and the matchday of the last one.
type Scored<'a> = BTreeMap<(&'a str, String), (u32, usize)>;

fn scored(site: &Site) -> Scored<'_> {
    let mut out = Scored::new();
    for m in site.matches.iter().filter(|m| m.score.is_some()) {
        for g in m.goals.iter().filter(|g| g.kind != GoalKind::Own) {
            let entry = out.entry((if g.home { &m.home } else { &m.away }, key(plain(&g.player)))).or_default();
            *entry = (entry.0 + 1, entry.1.max(m.matchday));
        }
    }
    out
}

fn drought(site: &Site, scored: &Scored, p: &SitePlayer) -> Option<usize> {
    let id_name = p.id.split_once(':')?.1.replace('_', " ");
    // A set, so that two spellings with the same key count once.
    let aliases = BTreeSet::from([key(plain(&p.name)), key(plain(&id_name))]);
    let found: Vec<_> = aliases.into_iter().filter_map(|name| scored.get(&(p.team.as_str(), name))).collect();
    if p.goals != Some(found.iter().map(|f| f.0).sum()) { return None }
    found.iter().map(|f| f.1).max().map(|day| site.forecast.matchday.saturating_sub(day))
}

pub fn league(site: &Site) -> Vec<Finding<'_>> {
    let day = site.forecast.matchday;
    if day < 5 { return vec![] }
    let people: BTreeMap<_,_> = site.players.iter().map(|p|(p.id.as_str(),p)).collect();
    let sample: Vec<_> = site.players.iter().filter_map(|p| {
        let r = p.projection.rates.as_ref()?;
        Some(Observation { id:&p.id, position:p.position.as_deref(), left:p.left,
            games:site.forecast.performance.get(&p.team)?.played, apps:p.apps?, goals:p.goals?,
            expected:r.expected_goals, upper:r.tail_probability, lower:r.lower_tail_probability })
    }).collect();
    let (scored, totals) = (scored(site), totals(site));
    let mut out = vec![];
    let mut seen = BTreeSet::new();
    for f in flags(day,&sample) {
        let p = people[f.id];
        let r = p.projection.rates.as_ref().unwrap();
        seen.insert(f.id);
        let slump = f.kind == Kind::Slump;
        out.push(Finding { player:p, kind:f.kind, strength:1.-f.probability,
            reason:Reason::Forecast { goals:p.goals.unwrap(), expected:r.expected_goals, tentative:f.tentative,
                drought:if slump { drought(site,&scored,p) } else { None }, last:if slump { p.last.as_ref() } else { None } } });
    }
    let mut fits: Vec<_> = site.players.iter().filter(|p| !p.left && p.position.as_deref()!=Some("GK") && !seen.contains(p.id.as_str()))
        .filter_map(|p| {
            let (goals,apps) = p.projection.rates.as_ref()?.earlier_record?;
            let before = f64::from(goals)/f64::from(apps);
            let here = f64::from(p.goals?)/f64::from(p.apps.filter(|a| *a>=6)?);
            // Require both a twofold difference and at least one goal per ten appearances.
            if before-here < 0.1 || before < 2.*here { return None }
            Some(Finding { player:p, kind:Kind::Fit, strength:before-here, reason:Reason::Earlier { before, here, rank:style(&totals,&p.team) } })
        }).collect();
    fits.sort_by(|a,b| b.strength.total_cmp(&a.strength).then(a.player.id.cmp(&b.player.id)));
    out.extend(fits);
    out
}

/// A small season for tests.
#[cfg(test)]
pub fn fixture() -> Site {
    use serde_json::json;
    let mut site: Site = serde_json::from_value(json!({
        "competition":"test","season":"1","updated":"","teams":[{"id":"A","name":"A","colors":[]},{"id":"B","name":"B","colors":[]}],
        "players":[],"transfers":[],"matches":[{"id":"A-B","matchday":8,"date":"","home":"A","away":"B","score":[1,2],
            "goals":[{"home":true,"minute":"23","player":"Both","kind":"g"}]}],
        "forecast":{"season":"1","basedOnMatches":10,"matchday":10,"draws":0,"modelVersion":"",
            "preseason":{"reconstructed":false,"cutoff":"","teams":{}},"current":{"teams":{}},"snapshots":[],
            "performance":{"A":{"played":10,"points":0,"expectedPoints":0,"diff":0,"tailProbability":1,"preseasonRank":2,"currentRank":2,"byMatchday":[]}},
            "fixtures":[],"matchups":{},"posterior":{"teams":[],"mean":[],"root":[],"drift":0}},
        "backtest":{"evaluation":{},"preseason":{},"playerCheck":{"players":0,"preseasonBetter":false}}
    })).unwrap();
    for (id,apps,goals,expected,former,left,role) in [
        ("Both",8,1,3.,10,false,"MF"),("Fit",6,0,0.5,8,false,"FW"),("Too soon",5,0,0.5,7,false,"FW"),
        ("Little change",8,1,0.5,3,false,"MF"),("Keeper",10,0,0.5,9,false,"GK"),("Left",10,0,0.5,8,true,"FW")] {
        site.players.push(serde_json::from_value(json!({"id":format!("A:{id}"),"name":id,"team":"A","position":role,
            "left":left,"apps":apps,"goals":goals,"last":{"competition":"test","apps":10,"goals":5},
            "projection":{"preseasonRate":0.1,"currentRate":0.1,"rateLow":0.1,"rateHigh":1,"shape":1,"expectedGoals":expected,
                "diff":0,"tailProbability":1,"lowerTailProbability":0.1,"teamMeanLambda":1,"earlierRecord":[former,20]}})).unwrap());
    }
    site
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unique_groups_with_measured_reasons() {
        let mut site = fixture();
        let list = league(&site);
        assert_eq!(list.len(),2);
        assert_eq!(list[0].player.name,"Both");
        assert!(matches!(list[0].reason,Reason::Forecast{drought:Some(2),last:Some(_),..}));
        assert_eq!(list[1].player.name,"Fit");
        assert!(matches!(list[1].reason,Reason::Earlier{rank:Some(("goals",2)),..}));
        site.matches[0].figures.insert("corners".into(), (1., 8.));
        assert!(matches!(league(&site)[1].reason,Reason::Earlier{rank:Some(("corners",2)),..}));
        site.matches.clear();
        assert!(matches!(league(&site)[1].reason,Reason::Earlier{rank:None,..}));
        site.forecast.matchday=4;
        assert!(league(&site).is_empty());
    }
}
