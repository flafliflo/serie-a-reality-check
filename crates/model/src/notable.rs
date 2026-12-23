//! The same selection is used at the season midpoint and on the current league page.
use crate::site::{Career, TransferKind};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind { Surprise, Slump, Fit }

pub struct Observation<'a> {
    pub id: &'a str,
    pub position: Option<&'a str>,
    pub left: bool,
    pub games: usize,
    pub apps: u32,
    pub goals: u32,
    pub expected: f64,
    pub upper: f64,
    pub lower: Option<f64>,
}

pub struct Flag<'a> {
    pub id: &'a str,
    pub kind: Kind,
    pub probability: f64,
    pub tentative: bool,
}

pub fn flags<'a>(day: usize, sample: &[Observation<'a>]) -> Vec<Flag<'a>> {
    if day < 5 { return vec![] }
    let mut flags = Vec::new();
    for kind in [Kind::Surprise, Kind::Slump] {
        let mut pool = Vec::new();
        let mut tested = 0;
        for p in sample.iter().filter(|p| !p.left && p.position != Some("GK")) {
            let (probability, qualifies) = match kind {
                Kind::Surprise if p.apps >= 5 => (p.upper, p.goals >= 3 && f64::from(p.goals) > p.expected),
                Kind::Slump if matches!(p.position, Some("FW" | "MF")) && p.expected >= 1.5
                    && (p.apps >= 8 || (p.games > 0 && p.apps as usize * 5 >= p.games * 3)) => {
                    let Some(lower) = p.lower else { continue };
                    (lower, f64::from(p.goals) < p.expected)
                }
                _ => continue,
            };
            // Keep the full exposure-eligible denominator, including non-scorers.
            tested += 1;
            if qualifies { pool.push((probability, p.id)); }
        }
        pool.sort_by(|a,b| a.0.total_cmp(&b.0).then(a.1.cmp(b.1)));
        let passed = pool.iter().enumerate().rfind(|(i,p)| p.0 <= 0.20 * (i+1) as f64 / tested as f64)
            .map_or(0, |(i,_)| i+1);
        flags.extend(pool.into_iter().take(passed.max(5)).enumerate().map(|(i,(probability,id))|
            Flag { id, kind, probability, tentative: i >= passed }));
    }
    flags
}

pub fn earlier_record(kind: TransferKind, career: &Career) -> Option<(u32,u32)> {
    if matches!(kind, TransferKind::Bought | TransferKind::LoanEnd | TransferKind::Promoted | TransferKind::Demoted) { return None }
    let (current, past) = career.clubs.split_last()?;
    if !current.now { return None }
    let mut clubs = std::collections::BTreeSet::new();
    let (goals, apps) = past.iter().rev().filter(|s| !s.now && s.club != current.club)
        .filter_map(|s| Some((&s.club, s.goals?, s.apps.filter(|a| *a >= 20)?)))
        .filter(|(club,_,_)| clubs.insert(*club)).take(2)
        .fold((0,0), |(g,a),(_,sg,sa)| (g+sg,a+sa));
    (apps > 0).then_some((goals,apps))
}

#[derive(Default, Serialize, Deserialize)]
pub struct GroupCheck {
    pub players: u32,
    pub appearances: u32,
    pub goals: u32,
    pub expected: f64,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Check {
    pub cutoff: usize,
    pub surprises: GroupCheck,
    pub slumps: GroupCheck,
    pub rest: GroupCheck,
    pub unmatched: [u32; 2],
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::site::Spell;

    fn player(id: &str) -> Observation<'_> {
        Observation { id, position:Some("FW"), left:false, games:10, apps:6, goals:3, expected:1.5, upper:0.1, lower:Some(0.1) }
    }

    #[test]
    fn exposure_direction_and_availability() {
        let mut p = player("one");
        let kinds = |p: &Observation| flags(10,std::slice::from_ref(p)).into_iter().map(|f| f.kind).collect::<Vec<_>>();
        assert!(flags(4,std::slice::from_ref(&p)).is_empty());
        assert_eq!(kinds(&p),[Kind::Surprise]);
        p.left=true; assert!(kinds(&p).is_empty()); p.left=false;
        p.position=Some("GK"); assert!(kinds(&p).is_empty()); p.position=Some("MF");
        p.apps=4; assert!(kinds(&p).is_empty()); p.apps=5;
        p.goals=2; assert!(kinds(&p).is_empty()); p.goals=0;
        assert!(kinds(&p).is_empty());
        p.apps=6; assert_eq!(kinds(&p),[Kind::Slump]);
        p.games=20; assert!(kinds(&p).is_empty()); p.apps=8;
        assert_eq!(kinds(&p),[Kind::Slump]);
        p.position=Some("DF"); assert!(kinds(&p).is_empty()); p.position=Some("FW");
        p.expected=1.49; assert!(kinds(&p).is_empty()); p.expected=2.;
        p.lower=None; assert!(kinds(&p).is_empty());
    }

    #[test]
    fn step_up_counts_non_scorers_and_marks_only_the_fill() {
        let ids: Vec<_> = (0..100).map(|i|i.to_string()).collect();
        let mut pool: Vec<_> = ids.iter().map(|id| player(id)).collect();
        for p in &mut pool[8..] { p.goals=0; p.lower=None; }
        pool[0].upper=0.003;
        pool[1].upper=0.0035;
        let out = flags(10,&pool);
        assert_eq!(out.len(),5);
        assert!(!out[0].tentative && !out[1].tentative && out[2..].iter().all(|f|f.tentative));
        for p in &mut pool[..7] { p.upper=0.0001; }
        assert_eq!(flags(10,&pool).len(),7);
    }

    #[test]
    fn only_prior_qualifying_stations_for_real_arrivals() {
        let spell = |club:&str,apps,goals,now| Spell { club:club.into(), years:String::new(), now, loan:false, apps:Some(apps), goals:Some(goals), conceded:None };
        let career = Career { born:None, clubs:vec![spell("old",60,50,false),spell("a",20,5,false),spell("b",30,6,false),
            spell("short",19,18,false), spell("here",50,20,false),spell("here",12,1,true)] };
        for kind in [TransferKind::LoanEnd,TransferKind::Promoted,TransferKind::Bought] { assert_eq!(earlier_record(kind,&career),None); }
        assert_eq!(earlier_record(TransferKind::Loan,&career),Some((11,50)));
    }
}
