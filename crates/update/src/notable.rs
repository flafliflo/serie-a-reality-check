use model::{math::round, notable::{self, Check, Kind, Observation}, players::{key, plain, preseason, tails},
    rules::Rules, site::Extras, types::*};
use std::collections::{BTreeMap, BTreeSet};

/// Refresh only player-derived fields, using the saved position priors on a local replay.
pub fn refresh(rules: &Rules, season: &Season, squads: &Players, projections: &mut Projections, extras: Option<&Extras>) -> Check {
    let played: Vec<_> = season.matches.iter().filter(|m| m.score().is_some()).collect();
    let days: BTreeSet<_> = played.iter().map(|m| m.matchday).collect();
    let cutoff = days.iter().take(days.len()/2).next_back().copied().unwrap_or(0);
    let mut check = Check { cutoff, ..Default::default() };
    let mut games = BTreeMap::<&str,[usize;2]>::new();
    let mut aliases = BTreeMap::<(&str,String), BTreeSet<&str>>::new();
    for p in &squads.players {
        let target = p.id.split_once(':').map_or("", |i| i.1).replace('_', " ");
        for name in [p.name.as_str(), &target, p.squad_target.as_deref().unwrap_or(&p.name)] {
            aliases.entry((&p.team_id,key(plain(name)))).or_default().insert(&p.id);
        }
    }
    let mut scored = BTreeMap::<&str,[u32;2]>::new();
    for m in played {
        let half = usize::from(m.matchday > cutoff);
        for team in [&m.home,&m.away] { games.entry(team).or_default()[half] += 1; }
        if let Some(s) = &m.scorers {
            for (team,events) in [(&m.home,&s.home),(&m.away,&s.away)] {
                for e in events.iter().filter(|e| e.kind != "ownGoal") {
                    match aliases.get(&(team,key(plain(&e.player)))) {
                        Some(ids) if ids.len()==1 => scored.entry(ids.first().unwrap()).or_default()[half] += 1,
                        _ => check.unmatched[half] += 1,
                    }
                }
            }
        }
    }
    let mut sample = vec![];
    let mut holdout = vec![];
    for p in &squads.players {
        let Some(proj) = projections.players.get_mut(&p.id) else { continue };
        let (Some(r),Some(basis),Some(apps),Some(goals)) = (&mut proj.rates,&proj.basis,p.apps,p.goals) else { continue };
        let (shape,beta) = preseason(&projections.position_priors[basis], p.last_season.as_ref(), rules);
        r.lower_tail_probability = Some(round(tails(goals,shape,beta,apps.into()).1,7));
        r.earlier_record = extras.and_then(|e| {
            let t = e.transfers.iter().find(|t| t.direction=="in" && t.team==p.team_id && t.player.as_ref()==Some(&p.id))?;
            notable::earlier_record(t.kind, e.careers.get(&p.id)?)
        });
        if p.left_club || apps==0 || p.position.as_deref()==Some("GK") { continue }
        let [first,second] = games.get(p.team_id.as_str()).copied().unwrap_or_default();
        if first==0 || second==0 { continue }
        let early = (f64::from(apps)*first as f64/(first+second) as f64).round() as u32;
        let [g1,g2] = scored.get(p.id.as_str()).copied().unwrap_or_default();
        let (upper,lower) = tails(g1,shape,beta,early.into());
        sample.push(Observation { id:&p.id, position:p.position.as_deref(), left:false, games:first, apps:early, goals:g1,
            expected:shape/beta*f64::from(early), upper, lower:Some(lower) });
        holdout.push((apps-early,g2,shape/beta));
    }
    let flags: BTreeMap<_,_> = notable::flags(days.len()/2,&sample).into_iter().map(|f|(f.id,f.kind)).collect();
    for (p,(apps,goals,rate)) in sample.iter().zip(holdout) {
        let group = match flags.get(p.id) { Some(Kind::Surprise)=>&mut check.surprises, Some(Kind::Slump)=>&mut check.slumps, _=>&mut check.rest };
        group.players += 1;
        group.appearances += apps;
        group.goals += goals;
        group.expected += rate*f64::from(apps);
    }
    check
}

#[cfg(test)]
mod tests {
    use super::*;
    use model::rules::SERIE_A;
    use serde_json::json;

    #[test]
    fn second_half_goals_cannot_change_the_midpoint_selection() {
        let names = ["Early", "Late"];
        let squads = Players {
            players: names.map(|name| Player {
                id: format!("A:{name}"), name: name.into(), team_id: "A".into(),
                position: Some("FW".into()), left_club: false, apps: Some(10),
                goals: Some(3), last_season: None, squad_target: None, conceded: None, yellow: None,
            }).into(), prior_pages: Map::new(),
        };
        let projection: Projection = serde_json::from_value(json!({
            "basis":"FW","preseasonRate":0.3,"currentRate":0.3,"rateLow":0.1,"rateHigh":0.6,
            "shape":3,"expectedGoals":3,"diff":0,"tailProbability":0.5,"teamMeanLambda":1
        })).unwrap();
        let mut projections = Projections {
            players: squads.players.iter().map(|p| (p.id.clone(),projection.clone())).collect(),
            position_priors: [("FW".into(),PositionPrior { mean:0.3, strength:10., players:2 })].into(),
            head_to_head: Map::new(), unmatched_scorers: vec![],
        };
        let mut season = Season { season:String::new(), teams:vec![], matches:vec![] };
        for day in 1..=10 {
            let goals = if day == 1 || day == 10 { 3 } else { 0 };
            let scorer = if day == 1 { "Early" } else { "Late" };
            season.matches.push(Match {
                id:day.to_string(), matchday:day, home:"A".into(), away:"B".into(), date:String::new(),
                kickoff:None, home_goals:Some(goals), away_goals:Some(0),
                scorers:Some(Scorers { home:(0..goals).map(|_| Scorer {
                    player:scorer.into(), minute:"10".into(), kind:"goal".into(),
                }).collect(), away:vec![] }),
            });
        }
        let check = refresh(&SERIE_A, &season, &squads, &mut projections, None);
        assert_eq!(check.cutoff, 5);
        assert_eq!((check.surprises.players,check.slumps.players,check.rest.players), (1,1,0));
        assert_eq!((check.surprises.goals,check.slumps.goals), (0,3));
        for group in [check.surprises,check.slumps] {
            assert_eq!(group.appearances,5);
            assert_eq!(group.expected,1.5);
        }
    }
}
