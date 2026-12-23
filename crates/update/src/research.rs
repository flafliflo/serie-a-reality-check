//! Offline walk-forward league experiments.
use crate::{Result, archive::{Rows,archive}};
use serde::Deserialize;
use std::{collections::{BTreeSet}, path::Path};
use model::{fit::{Games, Game, Likelihood, Posterior, fit, day_number}, sim::Scores, types::{History, Season}, rules::Rules};
use crate::backtest::{summary, benchmarks};
use serde_json::json;

#[derive(Clone)]
struct Row { day: i64, year: i32, tier: u8, h: String, a: String, score: [u8; 2] }
struct League { rows: Vec<Row>, cfg: model::fit::Settings, elo: [f64;2], country: String }

fn league(rows: &Rows, country: &str, rules: &Rules) -> Result<League> {
    let history: History = crate::load(rules, "history")?;
    let season: Season = crate::load(rules, "season")?;
    // Freeze the original deployed comparator, including after a new model is installed.
    let cfg=model::fit::Settings {half_life:if country=="en" {180.} else {365.},shrinkage:if country=="de" {12.} else {5.},drift:0.06,lean:0.};
    let elo=if country=="en" {[0.30,0.65]} else {[0.18,0.85]};
    let mut out = vec![];
    for ((c, year, tier), games) in rows {
        if c != country { continue; }
        if *tier == 1 && history.seasons.iter().any(|s| s.competition == rules.name && s.season.starts_with(&year.to_string())) {
            // Compare club sets across overlapping feeds before replacing the archive.
            let stored = history.seasons.iter().find(|s| s.competition == rules.name && s.season.starts_with(&year.to_string())).unwrap();
            let left: BTreeSet<_> = games.iter().flat_map(|(_,h,a,_)| [h,a]).collect();
            let right: BTreeSet<_> = stored.results.iter().flat_map(|(_,_,h,a,_,_)| [h,a]).collect();
            if left != right { return Err(format!("{c} {year}: archive-only {:?}, stored-only {:?}", left.difference(&right),right.difference(&left)).into()); }
            continue;
        }
        out.extend(games.iter().map(|(day,h,a,score)| Row {day:*day,year:*year,tier:*tier,h:h.clone(),a:a.clone(),score:*score}));
    }
    for s in history.seasons.iter().filter(|s| s.competition == rules.name) {
        let year = s.season[..4].parse()?;
        out.extend(s.results.iter().map(|(d,_,h,a,x,y)| Row { day:day_number(d),year,tier:1,h:h.clone(),a:a.clone(),score:[*x,*y] }));
    }
    out.extend(season.matches.iter().filter_map(|m| Some(Row { day:day_number(&m.date),year:2026,tier:1,h:m.home.clone(),a:m.away.clone(),score:m.score().map(|(x,y)| [x,y])? })));
    out.sort_by(|a,b| (a.day,&a.h,&a.a).cmp(&(b.day,&b.h,&b.a)));
    Ok(League { rows:out, cfg,elo, country:country.into() })
}

#[derive(Clone, Copy, Debug)]
struct Candidate {
    label: &'static str, half: f64, shrink: f64, retention: f64, tier_gap: f64, seasonal_home: bool, form: bool, short: bool, mix: f64, lean: f64,
}
const ANCHOR: Candidate = Candidate {label:"anchor",half:365.,shrink:5.,retention:1.,tier_gap:0.,seasonal_home:false,form:false,short:false,mix:0.,lean:0.};

type Chances = [f64;3];
#[derive(Clone, serde::Serialize, Deserialize)]
struct DayResult { day:i64, truth:usize, p:Chances, elo:Chances }
#[derive(Clone, Default, serde::Serialize, Deserialize)]
struct Run { games:Vec<DayResult>, points:Vec<[f64;4]> }

fn indexed(rows: &[&Row]) -> Games {
    let codes:Vec<_> = rows.iter().flat_map(|m| [&m.h,&m.a]).cloned().collect::<BTreeSet<_>>().into_iter().collect();
    let id=|s:&String| codes.binary_search(s).unwrap();
    let list = rows.iter().map(|m| Game {day:m.day,year:m.year,h:id(&m.h),a:id(&m.a),x:m.score[0].into(),y:m.score[1].into()}).collect();
    Games {codes,list}
}

fn shares(p:&Posterior,h:usize,a:usize) -> Chances {
    let mut out=[0.;3];
    for (x,y,v) in Scores::of(p,h,a).iter() { out[if x>y {0} else if x==y {1} else {2}] += v; }
    out
}

fn run_year(l:&League, year:i32, candidate:Candidate) -> Result<Run> {
    let c=candidate;
    let top:Vec<_>=l.rows.iter().filter(|r| r.tier==1 && r.year<=year && (!c.short || r.year>=if year>=2022 {2021} else {year-4})).collect();
    let gtop=indexed(&top);
    let (k,draw)=if c.short {(l.elo[0],l.elo[1])} else {(0.18,0.85)};
    let elos=benchmarks(&gtop,k,draw).1;
    // Ratings from before each day of this season.
    let mut ratings=std::collections::BTreeMap::new();
    if c.lean>0. { model::elo::walk(&gtop,k,draw,|day,r| {if day[0].year==year {ratings.insert(day[0].day,r.to_vec());}}); }
    let now:Vec<_>=top.iter().enumerate().filter(|(_,m)| m.year==year).collect();
    let first=now.first().ok_or("empty season")?.1.day;
    let entrants:Vec<_>=now.iter().flat_map(|(_,r)| [&r.h,&r.a]).cloned().collect::<BTreeSet<_>>().into_iter().collect();
    let input:Vec<_>=l.rows.iter().filter(|r| r.year<=year && (!c.short || r.year>=if year>=2022 {2021} else {year-4}) && (r.tier==1 || c.tier_gap>0.)).collect();
    let mut g=indexed(&input);
    // Add the between-season discount to the age used by the likelihood. Eligibility is always checked against the original date.
    for (m,row) in g.list.iter_mut().zip(&input) { m.day += ((year-row.year) as f64*c.retention.log2()*c.half).round() as i64; }
    let top_ids:Vec<_>=entrants.iter().map(|s| gtop.index(s)).collect();
    let standard=gtop.prior(year,&top_ids,c.shrink);
    let n=g.codes.len();
    let mut prior=model::fit::Prior {mean:vec![0.;2*n+3],precision:vec![c.shrink;2*n+3]};
    let previous:BTreeSet<_>=input.iter().filter(|r| r.year+1==year && r.tier==1).flat_map(|r| [&r.h,&r.a]).collect();
    let last_lower:BTreeSet<_>=input.iter().filter(|r| r.year+1==year && r.tier==2).flat_map(|r| [&r.h,&r.a]).collect();
    for (i,name) in g.codes.iter().enumerate() {
        for part in 0..2 {
            let j=i+part*n;
            if let Ok(t)=gtop.codes.binary_search(name) {
                prior.mean[j]=standard.mean[t+part*gtop.codes.len()];
                prior.precision[j]=standard.precision[t+part*gtop.codes.len()];
            }
            // Absolute attack and defence share one division offset. Returning teams retain their likelihood in both leagues.
            if c.tier_gap>0. && !previous.contains(name) && (last_lower.contains(name) || !gtop.codes.contains(name)) {
                prior.mean[j]=-c.tier_gap;
            }
        }
    }
    prior.precision[2*n..].copy_from_slice(&[0.05,0.1,12.]);
    let mut start=prior.mean.clone();
    let mut run=Run::default();
    let mut points=vec![0.;entrants.len()];
    let mut played=vec![0;entrants.len()];
    let rounds=2*(entrants.len()-1);
    let mut projected=vec![0.;entrants.len()];
    let mut elo_projected=projected.clone();
    for day in now.chunk_by(|a,b| a.1.day==b.1.day) {
        let date=day[0].1.day;
        let known=|i:usize,_:&Game| input[i].day<date;
        let slow=fit(&Likelihood::new(&g,known,date,c.half,&prior),&start)?;
        let form_prior=model::fit::Prior {mean:slow.p.clone(),precision:vec![30.;slow.p.len()]};
        let recent=if c.form { Some(fit(&Likelihood::new(&g,known,date,60.,&form_prior),&slow.p)?) } else {None};
        let mut posterior=Posterior::new(recent.as_ref().unwrap_or(&slow),&g.codes,&entrants,if c.short {l.cfg.drift} else {0.06});
        if c.seasonal_home {
            // Conditional season intercept with a normal prior around the long-run home effect.
            let mut total=0.;
            let mut expected=0.;
            for m in g.list.iter().filter(|m| m.year==year && m.day<date) {
                total+=m.x;
                expected+=(slow.p[2*n]+slow.p[2*n+1]+slow.p[m.h]-slow.p[n+m.a]).exp();
            }
            let j=2*entrants.len()+1;
            posterior.mean[j]+=((total+45.)/(expected+45.)).ln();
        }
        if c.lean>0. {
            let all=&ratings[&date];
            posterior.lean(&top_ids.iter().map(|&i| all[i]).collect::<Vec<_>>(),c.lean);
        }
        let idx=|s:&String| entrants.binary_search(s).unwrap();
        if date==first {
            // Freeze Elo before kickoff as well. A synthetic day of all possible fixtures contains no observations.
            let mut frozen=indexed(&top.iter().copied().filter(|r| r.day<date).collect::<Vec<_>>());
            let mut fixtures=vec![];
            for (h,home) in entrants.iter().enumerate() {
                for (a,away) in entrants.iter().enumerate().filter(|(a,_)| *a!=h) {
                    let mut index=|name:&String| frozen.codes.iter().position(|s| s==name).unwrap_or_else(|| { frozen.codes.push(name.clone()); frozen.codes.len()-1 });
                    let (hi,ai)=(index(home),index(away));
                    frozen.list.push(Game {day:date,year,h:hi,a:ai,x:0.,y:0.});
                    fixtures.push((h,a));
                }
            }
            let ep=benchmarks(&frozen,k,draw).1;
            for ((h,a),e) in fixtures.iter().zip(&ep[ep.len()-fixtures.len()..]) {
                let p=shares(&posterior,*h,*a);
                let q:[f64;3]=std::array::from_fn(|j| (1.-c.mix)*p[j]+c.mix*e[j]);
                elo_projected[*h]+=3.*e[0]+e[1]; elo_projected[*a]+=3.*e[2]+e[1];
                projected[*h]+=3.*q[0]+q[1]; projected[*a]+=3.*q[2]+q[1];
            }
        }
        for &(i,m) in day {
            let (h,a)=(idx(&m.h),idx(&m.a));
            let p=shares(&posterior,h,a);
            let e=elos[i];
            let truth=match m.score[0].cmp(&m.score[1]) {std::cmp::Ordering::Greater=>0,std::cmp::Ordering::Equal=>1,_=>2};
            run.games.push(DayResult {day:date,truth,p:std::array::from_fn(|j| (1.-c.mix)*p[j]+c.mix*e[j]),elo:e});
            points[h]+=[3.,1.,0.][truth]; points[a]+=[0.,1.,3.][truth];
            played[h]+=1; played[a]+=1;
        }
        start=slow.p;
    }
    if year<2026 {
        for i in 0..entrants.len() {
            let missing=rounds-played[i];

            if missing>1 {return Err(format!("too many missing games for {}",entrants[i]).into());}
            run.points.push([projected[i],elo_projected[i],points[i],missing as f64]);
        }
    }
    Ok(run)
}

fn pooled(leagues:&[League], years:&[i32], c:Candidate, cache:&Path) -> Result<Run> {
    let mut out=Run::default();
    // Each worker owns one league. All evaluations within a league stay chronological.
    let runs=std::thread::scope(|scope| {
        let tasks:Vec<_>=leagues.iter().map(|l| scope.spawn(move || -> std::result::Result<Run,String> {
            let mut all=Run::default();
            for &year in years {
                let mut spec=c;
                spec.mix=0.;
                if spec.short {spec.half=l.cfg.half_life;spec.shrink=l.cfg.shrinkage;}
                let key=format!("{}-{year}-{}-{}-{}-{}-{}-{}-{}-{}.json",l.country,spec.half,spec.shrink,spec.retention,spec.tier_gap,spec.seasonal_home,spec.form,spec.short,spec.lean);
                let path=cache.join(&key);
                let run:Run=if path.exists() {
                    serde_json::from_slice(&std::fs::read(&path).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?
                } else {
                    let r=run_year(l,year,spec).map_err(|e| format!("{key}: {e}"))?;
                    let temp=path.with_extension("tmp");
                    std::fs::write(&temp,serde_json::to_vec(&r).map_err(|e|e.to_string())?).and_then(|()| std::fs::rename(temp,path)).map_err(|e|e.to_string())?;
                    r
                };
                all.games.extend(run.games.into_iter().map(|mut g| {for j in 0..3 {g.p[j]=(1.-c.mix)*g.p[j]+c.mix*g.elo[j];} g}));
                all.points.extend(run.points.into_iter().map(|mut p| {p[0]=(1.-c.mix)*p[0]+c.mix*p[1]; p}));
            }
            Ok(all)
        })).collect();
        tasks.into_iter().map(|t|t.join().expect("league worker")).collect::<std::result::Result<Vec<_>,String>>()
    })?;
    for r in runs {out.games.extend(r.games);out.points.extend(r.points);}
    Ok(out)
}

fn loss(r:&Run)->f64 {r.games.iter().map(|m| -m.p[m.truth].max(1e-15).ln()).sum::<f64>()/r.games.len() as f64}
fn errors(r:&Run)->[f64;2] {
    let mut sum=[0.;2];
    for &[p,_,y,missing] in &r.points {
        let errors=[0.,1.,3.].map(|x| (p-y-x*missing).abs());
        sum[0]+=errors.into_iter().fold(f64::INFINITY,f64::min);
        sum[1]+=errors.into_iter().fold(0.,f64::max);
    }
    sum.map(|s|s/r.points.len() as f64)
}

pub fn run(folder:&Path)->Result<()> {
    use std::hash::{Hash,Hasher};
    let archive=archive(folder)?;
    let mut leagues=vec![];
    for (country,rules) in ["it","en","de"].into_iter().zip(model::rules::LEAGUES) {leagues.push(league(&archive,country,rules)?);}
    let mut hash=std::collections::hash_map::DefaultHasher::new();
    include_str!("research.rs").hash(&mut hash);
    include_str!("backtest.rs").hash(&mut hash);
    include_str!("../../model/src/fit.rs").hash(&mut hash);
    include_str!("../../model/src/sim.rs").hash(&mut hash);
    for l in &leagues {
        format!("{:?}{:?}",l.cfg,l.elo).hash(&mut hash);
        for r in &l.rows {(r.day,r.year,r.tier,&r.h,&r.a,r.score).hash(&mut hash);}
    }
    let cache=folder.join(format!(".research-{:016x}",hash.finish()));
    std::fs::create_dir_all(&cache)?;
    // Three complete common warm-up seasons, followed by six choosing seasons.
    let choose:Vec<_>=(2016..=2021).collect();
    let baseline=Candidate {label:"today",short:true,..ANCHOR};
    let anchor_loss=loss(&pooled(&leagues,&choose,ANCHOR,&cache)?);
    let mut grid=vec![];
    for half in [180.,270.,365.,540.] {for shrink in [5.,8.,12.] {
        grid.push(Candidate {label:"long history",half,shrink,..ANCHOR});
    }}
    let families=vec![
        grid, vec![Candidate {label:"summer",retention:0.65,..ANCHOR}],
        vec![Candidate {label:"joint divisions",tier_gap:0.35,..ANCHOR}],
        vec![Candidate {label:"season home",seasonal_home:true,..ANCHOR}],
        [0.25,0.5,0.75].map(|mix| Candidate {label:"Elo mix",mix,..ANCHOR}).to_vec(),
        vec![Candidate {label:"recent form",form:true,..ANCHOR}],
        [0.15,0.3,0.45,0.6].map(|lean| Candidate {label:"lean to Elo",lean,..ANCHOR}).to_vec(),
        [0.15,0.3,0.45,0.6].map(|lean| Candidate {label:"joint, lean to Elo",tier_gap:0.35,lean,..ANCHOR}).to_vec(),
    ];
    let mut finalists=vec![baseline,ANCHOR];
    let mut combined=Candidate {label:"combined",..ANCHOR};
    let mut wins=0;
    let mut tuning=vec![];
    let baseline_loss=loss(&pooled(&leagues,&choose,baseline,&cache)?);
    for (i,family) in families.into_iter().enumerate() {
        let mut best=None;
        for c in family {
            let score=loss(&pooled(&leagues,&choose,c,&cache)?);
            tuning.push(json!({"candidate":format!("{c:?}"),"logLoss":score}));
            if best.is_none_or(|(_,s)| score<s) {best=Some((c,score));}
        }
        let (c,score)=best.unwrap();
        finalists.push(c);
        // Added after the first report, so they stay out of the combination that was fixed before.
        if i>=6 {continue;}
        if score < if i==0 {baseline_loss} else {anchor_loss} {
            wins+=1;
            match i {0=>{combined.half=c.half;combined.shrink=c.shrink;},1=>combined.retention=c.retention,2=>combined.tier_gap=c.tier_gap,3=>combined.seasonal_home=true,4=>combined.mix=c.mix,_=>combined.form=true}
        }
    }
    if wins>=2 {finalists.push(combined);}
    let mut periods=vec![];
    for (label,years) in [("choose",choose),("confirm",vec![2022,2023,2024]),("2025/26",vec![2025]),("2026/27",vec![2026])] {
        let base=pooled(&leagues,&years,baseline,&cache)?;
        let bp:Vec<_>=base.games.iter().map(|g|g.p).collect();
        let ep:Vec<_>=base.games.iter().map(|g|g.elo).collect();
        let truth:Vec<_>=base.games.iter().map(|g|g.truth).collect();
        let days:Vec<_>=base.games.iter().map(|g|g.day).collect();
        for &c in &finalists {
            let r=pooled(&leagues,&years,c,&cache)?;
            let p:Vec<_>=r.games.iter().map(|g|g.p).collect();
            if !r.games.iter().map(|g|(g.day,g.truth)).eq(base.games.iter().map(|g|(g.day,g.truth))) {return Err("unaligned forecast rows".into());}
            let scores=summary([("candidate",&p),("today",&bp),("elo",&ep)],&truth,&days);
            periods.push(json!({"period":label,"candidate":c.label,"settings":format!("{c:?}"),"scores":scores,"pointsMAE":(!r.points.is_empty()).then(||errors(&r))}));
        }
    }
    println!("{}",serde_json::to_string_pretty(&json!({"tuning":tuning,"results":periods}))?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn later_scores_do_not_change_opening_predictions() {
        let mut l=League {rows:vec![],cfg:model::fit::Settings {half_life:365.,shrinkage:5.,drift:0.06,lean:0.},elo:[0.18,0.85],country:String::new()};
        for y in 2025..=2026 {for (i,(h,a)) in [("a","b"),("b","a")].into_iter().enumerate() {
            l.rows.push(Row {day:i64::from(y)*366+i as i64,year:y,tier:1,h:h.into(),a:a.into(),score:[1,0]});
        }}
        let c=Candidate {form:true,seasonal_home:true,tier_gap:0.35,retention:0.65,..ANCHOR};
        let initial=run_year(&l,2026,c).unwrap();
        l.rows[2].score=[0,4]; l.rows[3].score=[4,0];
        assert_eq!(initial.games[0].p,run_year(&l,2026,c).unwrap().games[0].p);
    }
}

