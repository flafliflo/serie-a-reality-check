//! What a club's results say about its style, strengths and weak spots.
use crate::data::{db, fc, now, player, site};
use crate::matchup::typical;
use model::site::*;

#[derive(Clone)]
pub struct Timed {
    pub game: &'static SiteMatch,
    pub goal: &'static Goal,
    pub base: u32,
    extra: u32,
    pub ours: bool,
    pub us: u32,
    pub them: u32,
}

/// Every goal in a club's league games in order, with the running score from its side.
pub fn timeline(site: &'static Site, team: &str) -> Vec<Timed> {
    let mut games: Vec<_> = site.matches.iter().filter(|m| m.score.is_some() && (m.home == team || m.away == team)).collect();
    games.sort_by_key(|m| (m.matchday, &m.date));
    games.into_iter().flat_map(|game| {
        let mut goals: Vec<_> = game.goals.iter().map(|goal| {
            let (base, extra) = goal.minute.split_once('+').unwrap_or((&goal.minute, "0"));
            Timed { game, goal, base: base.parse().unwrap_or(0), extra: extra.parse().unwrap_or(0), ours: (game.home == team) == goal.home, us: 0, them: 0 }
        }).collect();
        goals.sort_by_key(|g| (g.base, g.extra));
        let (mut us, mut them) = (0, 0);
        for g in &mut goals {
            if g.ours { us += 1 } else { them += 1 }
            (g.us, g.them) = (us, them);
        }
        goals
    }).collect()
}

/// Quarter hours 0 to 5. Added time belongs to the half it ends.
fn quarter(base: u32) -> usize {
    ((base.max(1) - 1) / 15).min(5) as usize
}

pub fn scorer(site: &'static Site, team: &str, g: &Goal) -> Option<&'static SitePlayer> {
    if g.kind == GoalKind::Own { None } else { site.players.iter().find(|p| p.team == team && p.name == g.player) }
}

pub struct Profile {
    pub games: usize,
    pub scored_by: [u32; 6],
    pub conceded_by: [u32; 6],
    pub star: String,
    values: [Option<f64>; 10],
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Metric {
    Scored,
    Conceded,
    Late,
    Early,
    Dropped,
    Behind,
    Star,
    HomePoints,
    AwayPoints,
    Support,
}
use Metric::*;
const METRICS: [Metric; 10] = [Scored, Conceded, Late, Early, Dropped, Behind, Star, HomePoints, AwayPoints, Support];

impl Metric {
    fn high_is_good(self) -> bool {
        matches!(self, Scored | Behind | HomePoints | AwayPoints | Support)
    }
}

pub fn profile(site: &'static Site, team: &str) -> Profile {
    let own: Vec<_> = site.matches.iter().filter(|m| m.score.is_some() && (m.home == team || m.away == team)).collect();
    let goals = timeline(site, team);
    let points = |m: &SiteMatch| {
        let (x, y) = m.score.expect("played");
        f64::from(if m.home == team { model::sim::win_points(x, y) } else { model::sim::win_points(y, x) })
    };
    let mean = |v: Vec<f64>| if v.is_empty() { None } else { Some(v.iter().sum::<f64>() / v.len() as f64) };
    let n = own.len().max(1) as f64;
    // Goals by forwards, midfielders, defenders and others.
    let mut roles = [0u32; 4];
    let mut scorers: Vec<(&str, u32)> = vec![];
    let (mut scored_by, mut conceded_by) = ([0; 6], [0; 6]);
    let (mut late, mut early) = (0., 0.);
    for g in &goals {
        if !g.ours {
            conceded_by[quarter(g.base)] += 1;
            late += f64::from(g.base > 75);
            early += f64::from(g.base <= 30);
            continue;
        }
        scored_by[quarter(g.base)] += 1;
        let role = scorer(site, team, g.goal).and_then(|p| p.position.as_deref());
        roles[match role { Some("FW") => 0, Some("MF") => 1, Some("DF") => 2, _ => 3 }] += 1;
        if g.goal.kind != GoalKind::Own {
            match scorers.iter_mut().find(|s| s.0 == g.goal.player) {
                Some(s) => s.1 += 1,
                None => scorers.push((&g.goal.player, 1)),
            }
        }
    }
    let ours = scored_by.iter().sum::<u32>();
    // On equal goals the one who scored first.
    let best = scorers.iter().rev().max_by_key(|s| s.1).copied().unwrap_or(("", 0));
    let of = |m: &SiteMatch| goals.iter().filter(|g| g.game.id == m.id).collect::<Vec<_>>();
    let dropped: f64 = own.iter().filter(|m| of(m).iter().any(|g| g.us > g.them)).map(|m| 3. - points(m)).sum();
    let behind = own.iter().filter(|m| of(m).first().is_some_and(|g| !g.ours)).map(|m| points(m)).collect();
    let at = |home: bool| mean(own.iter().filter(|m| (m.home == team) == home).map(|m| points(m)).collect());
    Profile {
        games: own.len(),
        scored_by,
        conceded_by,
        star: best.0.into(),
        values: [
            Some(f64::from(ours) / n), Some(f64::from(conceded_by.iter().sum::<u32>()) / n), Some(late / n), Some(early / n), Some(dropped / n),
            mean(behind), Some(if ours > 0 { f64::from(best.1) / f64::from(ours) } else { 0. }), at(true), at(false), Some(f64::from(roles[1] + roles[2]) / n),
        ],
    }
}

#[derive(Clone)]
pub struct Finding {
    pub metric: Metric,
    pub value: f64,
    pub league: f64,
    pub rank: usize,
    /// Standard deviations from the league average. Positive is good.
    score: f64,
}

/// Each measure compared with the league, best first.
fn findings(team: &str) -> Vec<Finding> {
    let mut out: Vec<Finding> = METRICS.iter().enumerate().filter_map(|(i, &metric)| {
        let value = db().profiles[team].values[i]?;
        let all: Vec<f64> = db().profiles.values().filter_map(|p| p.values[i]).collect();
        let n = all.len() as f64;
        let league = all.iter().sum::<f64>() / n;
        let spread = (all.iter().map(|v| (v - league).powi(2)).sum::<f64>() / n).sqrt();
        let good = if metric.high_is_good() { 1. } else { -1. };
        let rank = 1 + all.iter().filter(|v| (**v - value) * good > 0.).count();
        Some(Finding { metric, value, league, rank, score: if spread > 0. { (value - league) / spread * good } else { 0. } })
    }).collect();
    out.sort_by(|a, b| b.score.total_cmp(&a.score));
    out
}

pub fn weaknesses(team: &str) -> Vec<Finding> {
    findings(team).into_iter().rev().filter(|f| f.score < -0.5).take(3).collect()
}
pub fn strengths(team: &str) -> Vec<Finding> {
    findings(team).into_iter().filter(|f| f.score > 0.5).take(3).collect()
}

/// Scorers from clubs expected to finish lower. Numbers only: price and willingness are unknown.
pub fn targets(team: &str, roles: &[&str]) -> Vec<(&'static SitePlayer, f64)> {
    let mut v: Vec<_> = site().players.iter()
        .filter(|p| !p.left && p.team != team && p.position.as_deref().is_some_and(|r| roles.contains(&r)) && p.apps.unwrap_or(0) >= 8 && now(&p.team).exp_rank > now(team).exp_rank)
        .filter_map(|p| Some((p, typical(p)?))).collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    v.truncate(3);
    v
}

pub struct Eleven {
    pub shape: String,
    /// Goalkeeper first, forwards last.
    pub lines: Vec<Vec<&'static SitePlayer>>,
}

/// The most used eleven that forms a normal shape. Knows nothing about injuries, suspensions or tactics.
pub fn best_eleven(team: &str) -> Option<Eleven> {
    let role = |r: &str| {
        let mut v: Vec<_> = site().players.iter().filter(|p| p.team == team && !p.left && p.apps.unwrap_or(0) > 0 && p.position.as_deref() == Some(r)).collect();
        v.sort_by_key(|p| (std::cmp::Reverse((p.apps, p.goals)), &p.name));
        v
    };
    let (gk, df, mf, fw) = (role("GK"), role("DF"), role("MF"), role("FW"));
    let uses = |v: &[&SitePlayer], n: usize| v.iter().take(n).filter_map(|p| p.apps).sum::<u32>();
    let mut best: Option<(u32, [usize; 3])> = None;
    for d in 3..=5 {
        for m in 2..=5 {
            for f in 1..=3 {
                if d + m + f == 10 && df.len() >= d && mf.len() >= m && fw.len() >= f {
                    let total = uses(&df, d) + uses(&mf, m) + uses(&fw, f);
                    if best.is_none_or(|b| total > b.0) {
                        best = Some((total, [d, m, f]));
                    }
                }
            }
        }
    }
    let (_, [d, m, f]) = best.filter(|_| !gk.is_empty())?;
    Some(Eleven { shape: format!("{d}-{m}-{f}"), lines: vec![gk[..1].to_vec(), df[..d].to_vec(), mf[..m].to_vec(), fw[..f].to_vec()] })
}

/// Serie A bans a player after 5, 10, 14, 17 and 19 yellow cards.
pub fn one_from_ban(p: &SitePlayer) -> bool {
    [4, 9, 13, 16, 18].contains(&p.yellow.unwrap_or(0))
}

#[derive(Clone, Copy)]
pub struct Newcomer {
    pub deal: &'static Transfer,
    pub player: &'static SitePlayer,
}

pub fn newcomers() -> Vec<Newcomer> {
    site().transfers.iter().filter(|t| t.direction == "in").filter_map(|deal| Some(Newcomer { deal, player: player(deal.player.as_deref()?)? })).collect()
}

#[derive(Clone, Copy)]
pub enum Impact {
    Hit,
    Regular,
    Rotation,
    Fringe,
    Behind,
}

/// A plain reading of a signing: goals against the prediction first, then how often he plays.
pub fn impact(p: &SitePlayer) -> Impact {
    let share = f64::from(p.apps.unwrap_or(0)) / db().profiles[p.team.as_str()].games.max(1) as f64;
    match crate::data::diff(p).unwrap_or(0.) {
        d if d >= 2. => Impact::Hit,
        d if d <= -1.5 => Impact::Behind,
        _ if share >= 0.7 => Impact::Regular,
        _ if share >= 0.3 => Impact::Rotation,
        _ => Impact::Fringe,
    }
}

/// Clubs ordered by points against the prediction, best first.
pub fn by_performance() -> Vec<&'static str> {
    let mut v: Vec<_> = fc().performance.keys().map(String::as_str).collect();
    v.sort_by(|a, b| fc().performance[*b].diff.total_cmp(&fc().performance[*a].diff));
    v
}
