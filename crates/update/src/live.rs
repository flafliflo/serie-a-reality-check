//! Live scores and match statistics from Highlightly. The free plan allows 100 requests a day, so every request counts.
use crate::{Result, clubs::CLUBS, iso};
use model::live::*;
use serde_json::Value;
use std::{collections::BTreeMap, path::Path, time::Duration};

const BASE: &str = "https://soccer.highlightly.net";
const LEAGUE: &str = "115669";
const SEASON: &str = "2026";
/// Requests that are never used, so that a manual run still works.
const RESERVE: u32 = 8;
/// A job on GitHub may last six hours.
const SHIFT: u64 = 345 * 60;
/// From kick-off to the final whistle, with added time.
const GAME: u64 = 115 * 60;
const LOOKS: u32 = 4;

pub struct Answer {
    pub status: u16,
    pub left: Option<u32>,
    pub body: Vec<u8>,
}

/// How requests leave the program. Tests replace it.
pub type Send = Box<dyn Fn(&str, &[(&str, &str)]) -> std::result::Result<Answer, String>>;

pub struct Api {
    send: Send,
    pub left: u32,
}

impl Api {
    /// None without a key: the site works without live data.
    pub fn new() -> Option<Api> {
        let key = std::env::var("HIGHLIGHTLY_KEY").ok().map(|k| k.trim().to_string()).filter(|k| !k.is_empty())?;
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(40)))
            .http_status_as_error(false)
            // The key must not follow a redirect to another address.
            .max_redirects(0)
            .tls_config(ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls).root_certs(ureq::tls::RootCerts::PlatformVerifier).build())
            .build()
            .into();
        let send = move |path: &str, query: &[(&str, &str)]| {
            let mut reply = agent.get(format!("{BASE}{path}")).header("x-rapidapi-key", &key).query_pairs(query.iter().copied()).call().map_err(|e| e.to_string())?;
            let left = reply.headers().get("x-ratelimit-requests-remaining").and_then(|h| h.to_str().ok()?.trim().parse().ok());
            let body = reply.body_mut().with_config().limit(8 << 20).read_to_vec().map_err(|e| e.to_string())?;
            Ok(Answer { status: reply.status().as_u16(), left, body })
        };
        Some(Api { send: Box::new(send), left: 100 })
    }

    /// None if there is nothing yet. A server fault is worth one more try, a refusal is not.
    fn get(&mut self, path: &str, query: &[(&str, &str)]) -> Result<Option<Value>> {
        let mut reason = String::new();
        for _ in 0..2 {
            if self.left == 0 {
                return Err("no requests left today".into());
            }
            self.left -= 1;
            match (self.send)(path, query) {
                Err(e) => reason = e,
                Ok(a) => {
                    self.left = a.left.unwrap_or(self.left);
                    match a.status {
                        200 => return Ok(Some(serde_json::from_slice(&a.body).map_err(|e| format!("{path}: {e}"))?)),
                        404 => return Ok(None),
                        401 | 403 => return Err(format!("{path}: the key was refused ({})", a.status).into()),
                        s if s < 500 => return Err(format!("{path}: status {s}").into()),
                        s => reason = format!("status {s}"),
                    }
                }
            }
        }
        Err(format!("{path}: {reason}").into())
    }

    fn day(&mut self, date: &str) -> Result<Vec<(u64, LiveGame)>> {
        let page = self.get("/matches", &[("date", date), ("leagueId", LEAGUE), ("season", SEASON)])?;
        Ok(page.iter().flat_map(|p| games(&p["data"])).collect())
    }

    fn season(&mut self) -> Result<Vec<(u64, LiveGame)>> {
        let mut all = vec![];
        for offset in ["0", "100", "200", "300"] {
            let Some(page) = self.get("/matches", &[("leagueId", LEAGUE), ("season", SEASON), ("limit", "100"), ("offset", offset)])? else { break };
            all.extend(games(&page["data"]));
            if page["pagination"]["totalCount"].as_u64().unwrap_or(0) <= offset.parse::<u64>()? + 100 {
                break;
            }
        }
        Ok(all)
    }

    fn figures(&mut self, number: u64, id: &str) -> Result<Figures> {
        Ok(self.get(&format!("/statistics/{number}"), &[])?.map(|v| figures(&v, id)).unwrap_or_default())
    }
}

fn club(name: &str) -> Option<&'static str> {
    let short = match name {
        "AC Milan" => "Milan",
        "AS Roma" => "Roma",
        other => other,
    };
    CLUBS.iter().find(|c| c.name == short).map(|c| c.id)
}

fn phase(text: &str) -> Phase {
    match text {
        "Not started" | "To be announced" => Phase::Before,
        "First half" => Phase::First,
        "Half time" => Phase::Break,
        "Second half" | "In progress" | "Extra time" => Phase::Second,
        "Finished" | "Finished after extra time" | "Finished after penalties" | "Awarded" => Phase::Over,
        _ => Phase::Off,
    }
}

/// The games of an answer with their numbers. One that cannot be read is reported and left out.
fn games(list: &Value) -> Vec<(u64, LiveGame)> {
    let read = |m: &Value| -> Option<(u64, LiveGame)> {
        let side = |k: &str| club(m[k]["name"].as_str()?);
        let kickoff = m["date"].as_str()?;
        seconds(kickoff)?;
        let score = m["state"]["score"]["current"].as_str().and_then(|s| {
            let (x, y) = s.split_once('-')?;
            Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
        });
        let game = LiveGame {
            id: format!("{}-{}", side("homeTeam")?, side("awayTeam")?),
            kickoff: kickoff.into(),
            phase: phase(m["state"]["description"].as_str()?),
            minute: m["state"]["clock"].as_u64().and_then(|c| c.try_into().ok()),
            score,
            figures: Figures::new(),
            looks: 0,
        };
        Some((m["id"].as_u64()?, game))
    };
    let list = list.as_array().map_or(&[][..], |l| l);
    list.iter().filter_map(|m| read(m).or_else(|| {
        println!("::warning::Skipped {} against {}", m["homeTeam"]["name"], m["awayTeam"]["name"]);
        None
    })).collect()
}

/// The figures the site shows. A figure that one side lacks is left out.
fn figures(list: &Value, id: &str) -> Figures {
    let side = |id: &str| -> BTreeMap<String, f64> {
        let team = list.as_array().into_iter().flatten().find(|t| t["team"]["name"].as_str().and_then(club) == Some(id));
        let values = team.and_then(|t| t["statistics"].as_array()).into_iter().flatten();
        values.filter_map(|s| Some((s["displayName"].as_str()?.to_lowercase(), s["value"].as_f64()?))).collect()
    };
    let Some((home, away)) = id.split_once('-') else { return Figures::new() };
    let (home, away) = (side(home), side(away));
    let mut out = Figures::new();
    let mut add = |name: &str, value: &dyn Fn(&BTreeMap<String, f64>) -> Option<f64>| {
        if let (Some(x), Some(y)) = (value(&home), value(&away)) {
            let round = |v: f64| (v * 1000.).round() / 1000.;
            out.insert(name.into(), (round(x), round(y)));
        }
    };
    for (name, theirs) in [
        ("possession", "possession"), ("xg", "expected goals"), ("onTarget", "shots on target"), ("chances", "big chances created"), ("corners", "corners"),
        ("fouls", "fouls"), ("offsides", "offsides"), ("saves", "goalkeeper saves"), ("yellow", "yellow cards"), ("red", "red cards"),
    ] {
        add(name, &|s| s.get(theirs).copied());
    }
    add("shots", &|s| Some(s.get("shots on target")? + s.get("shots off target")? + s.get("blocked shots")?));
    add("passes", &|s| s.get("total passes").filter(|t| **t > 0.).and_then(|t| Some(s.get("successful passes")? / t)));
    out
}

/// Seconds since 1970 of a UTC time stamp.
fn seconds(text: &str) -> Option<u64> {
    let part = |a: usize, b: usize| text.get(a..b)?.parse::<i64>().ok();
    let (y, m, d) = (part(0, 4)?, part(5, 7)?, part(8, 10)?);
    let y = y - i64::from(m <= 2);
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let days = y.div_euclid(400) * 146_097 + y.rem_euclid(400) * 365 + y.rem_euclid(400) / 4 - y.rem_euclid(400) / 100 + doy - 719_468;
    u64::try_from(days * 86_400 + part(11, 13)? * 3600 + part(14, 16)? * 60 + part(17, 19)?).ok()
}

fn start(g: &LiveGame) -> u64 {
    seconds(&g.kickoff).unwrap_or(u64::MAX)
}

/// Whether the game still needs watching. After four hours nobody updates it any more.
fn open(g: &LiveGame, now: u64) -> bool {
    !g.phase.done() && now < start(g).saturating_add(4 * 3600)
}

/// How many looks at the statistics are due by now: in the first half, at the break, late and at the end.
fn due(g: &LiveGame) -> u8 {
    match (g.phase, g.minute.unwrap_or(0)) {
        (Phase::Over, _) => 4,
        (Phase::Second, 70..) => 3,
        (Phase::Break | Phase::Second, _) => 2,
        (Phase::First, 25..) => 1,
        _ => 0,
    }
}

/// Seconds until the next question. None: nothing left to do, or no requests left to do it with.
fn pause(now: u64, games: &[LiveGame], left: u32) -> Option<u64> {
    let open: Vec<&LiveGame> = games.iter().filter(|g| open(g, now)).collect();
    let first = open.iter().map(|g| start(g)).min()?;
    if first > now {
        return Some(first - now + 60);
    }
    // Minutes in which at least one game is on. Overlapping games share a question.
    let mut spans: Vec<(u64, u64)> = open.iter().map(|g| (start(g).max(now), (start(g) + GAME).max(now + 600))).collect();
    spans.sort_unstable();
    let (mut playing, mut end) = (0, now);
    for (a, b) in spans {
        playing += b.saturating_sub(a.max(end));
        end = end.max(b);
    }
    let looks: u32 = open.iter().map(|g| LOOKS - u32::from(g.looks).min(LOOKS)).sum();
    let free = left.checked_sub(RESERVE).filter(|l| *l > 0)?;
    // At least half of what is left goes to the scores.
    let polls = free.saturating_sub(looks).max(free / 2).max(1);
    Some((playing / u64::from(polls)).clamp(300, 1800))
}

/// Keeps what an earlier answer already knew about the same games.
fn merge(fresh: Vec<(u64, LiveGame)>, old: &[LiveGame]) -> Vec<(u64, LiveGame)> {
    fresh.into_iter().map(|(n, mut g)| {
        if let Some(o) = old.iter().find(|o| o.id == g.id) {
            (g.figures, g.looks) = (o.figures.clone(), o.looks);
        }
        (n, g)
    }).collect()
}

/// Watches the games of today. `publish` puts the new file online.
pub fn watch(api: &mut Api, old: Option<Live>, clock: &dyn Fn() -> u64, sleep: &dyn Fn(Duration), publish: &dyn Fn(&Live) -> Result<()>) -> Result<()> {
    let end = clock() + SHIFT;
    let today = iso(clock())[..10].to_string();
    let mut known: Vec<LiveGame> = old.map(|l| l.games).unwrap_or_default();
    let mut failures = 0;
    loop {
        match api.day(&today) {
            Ok(fresh) => {
                failures = 0;
                let mut games = merge(fresh, &known);
                if games.is_empty() {
                    println!("No games today.");
                    return Ok(());
                }
                for (number, g) in &mut games {
                    if due(g) > g.looks && api.left > RESERVE {
                        g.looks = due(g);
                        match api.figures(*number, &g.id) {
                            Ok(f) if !f.is_empty() => g.figures = f,
                            Ok(_) => {}
                            Err(e) => println!("::warning::{}: {e}", g.id),
                        }
                    }
                }
                known = games.into_iter().map(|g| g.1).collect();
                known.sort_by(|a, b| (&a.kickoff, &a.id).cmp(&(&b.kickoff, &b.id)));
                publish(&Live { at: iso(clock()), games: known.clone() })?;
            }
            Err(e) if known.is_empty() || failures == 3 => return Err(e),
            Err(e) => {
                failures += 1;
                println!("::warning::{e}");
            }
        }
        let now = clock();
        let Some(wait) = pause(now, &known, api.left) else { break };
        // A later job takes over when the wait does not fit into this one.
        if now + wait > end {
            break;
        }
        println!("{} open, next look in {} min, {} requests left", known.iter().filter(|g| open(g, now)).count(), wait / 60, api.left);
        sleep(Duration::from_secs(wait));
    }
    Ok(())
}

/// Puts the file on its own branch, always as a single commit.
pub fn publish(dir: &Path, live: &Live) -> Result<()> {
    std::fs::write(dir.join("live.json"), serde_json::to_vec(live)?)?;
    let git = |args: &[&str]| -> Result<()> {
        let ok = std::process::Command::new("git").arg("-C").arg(dir).args(args).status()?.success();
        if ok { Ok(()) } else { Err(format!("git {} failed", args[0]).into()) }
    };
    git(&["checkout", "-q", "--orphan", "next"])?;
    git(&["add", "live.json"])?;
    git(&["commit", "-qm", "Live scores"])?;
    git(&["branch", "-qM", "live"])?;
    // A lost push is made good by the next one.
    if let Err(e) = git(&["push", "-qf", "origin", "live"]) {
        println!("::warning::{e}");
    }
    Ok(())
}

/// Fetches statistics that finished games still lack, the newest first.
pub fn complete(api: &mut Api, stats: &mut Statistics, played: &[(String, String)], now: u64) -> Result<usize> {
    let missing: Vec<&String> = {
        let mut m: Vec<_> = played.iter().filter(|(_, id)| !stats.games.contains_key(id)).collect();
        m.sort_by(|a, b| b.cmp(a));
        m.into_iter().map(|p| &p.1).collect()
    };
    let old = seconds(&format!("{}T00:00:00Z", stats.listed)).is_none_or(|s| now >= s + 3 * 86_400);
    // On a match day the requests belong to the live scores. The known kick-offs tell without asking.
    let busy = stats.kickoffs.values().filter(|k| k.get(..10) == iso(now).get(..10)).filter_map(|k| seconds(k)).any(|k| now < k + 3 * 3600);
    if !old && (missing.is_empty() || busy) {
        return Ok(0);
    }
    let all = api.season()?;
    stats.listed = iso(now)[..10].into();
    stats.kickoffs.extend(all.iter().map(|(_, g)| (g.id.clone(), g.kickoff.clone())));
    // The list may name games of today that were not known before.
    let games: Vec<LiveGame> = all.iter().map(|g| g.1.clone()).collect();
    if games.iter().any(|g| open(g, now) && g.kickoff.get(..10) == Some(&stats.listed)) {
        println!("Games today, statistics wait.");
        return Ok(0);
    }
    let mut added = 0;
    for id in missing {
        let Some((number, _)) = all.iter().find(|(_, g)| g.id == *id && g.phase == Phase::Over) else { continue };
        if api.left <= RESERVE {
            break;
        }
        match api.figures(*number, id) {
            Ok(f) if !f.is_empty() => {
                stats.games.insert(id.clone(), f);
                added += 1;
            }
            Ok(_) => println!("{id}: no statistics yet"),
            // Keep what is already there.
            Err(e) => {
                println!("::warning::{e}");
                break;
            }
        }
    }
    Ok(added)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::{cell::{Cell, RefCell}, rc::Rc};

    fn row(home: &str, away: &str, date: &str, state: &str, clock: Option<u32>, score: Option<&str>) -> Value {
        json!({"id": 7, "date": date, "homeTeam": {"name": home}, "awayTeam": {"name": away}, "state": {"clock": clock, "description": state, "score": {"current": score}}})
    }
    fn game(kickoff: &str, phase: Phase, looks: u8) -> LiveGame {
        LiveGame { id: "ROM-JUV".into(), kickoff: kickoff.into(), phase, minute: None, score: None, figures: Figures::new(), looks }
    }
    const T: &str = "2026-12-20T19:45:00.000Z";

    #[test]
    fn times() {
        for s in [0, 951_782_400, 1_798_000_000] {
            assert_eq!(seconds(&iso(s)), Some(s));
        }
        assert_eq!(seconds("soon"), None);
    }

    #[test]
    fn reads_games_and_skips_strangers() {
        let list = json!([row("AS Roma", "Juventus", T, "Second half", Some(63), Some("2 - 1")), row("Real Madrid", "Lazio", T, "Finished", None, None)]);
        let found = games(&list);
        assert_eq!(found.len(), 1);
        let g = &found[0].1;
        assert_eq!((g.id.as_str(), g.phase, g.minute, g.score), ("ROM-JUV", Phase::Second, Some(63), Some((2, 1))));
        assert!(CLUBS.iter().all(|c| club(c.name) == Some(c.id)));
    }

    #[test]
    fn figures_are_never_invented() {
        let side = |n: &str, more: Value| {
            let mut s = vec![json!({"value": 4, "displayName": "Shots on target"}), json!({"value": 3, "displayName": "Shots off target"}), json!({"value": 4, "displayName": "Blocked shots"})];
            s.extend(more.as_array().unwrap().clone());
            json!({"team": {"name": n}, "statistics": s})
        };
        // The away side comes first here, and only one side has a possession value.
        let list = json!([side("Juventus", json!([{"value": 1.5512, "displayName": "Expected Goals"}])), side("AS Roma", json!([{"value": 0.54, "displayName": "Possession"}, {"value": 1.64, "displayName": "Expected goals"}]))]);
        let f = figures(&list, "ROM-JUV");
        assert_eq!(f["xg"], (1.64, 1.551));
        assert_eq!(f["shots"], (11., 11.));
        assert!(!f.contains_key("possession") && !f.contains_key("passes"));
    }

    #[test]
    fn pauses_fit_the_quota() {
        let k = seconds(T).unwrap();
        assert_eq!(pause(k - 3600, &[game(T, Phase::Before, 0)], 90), Some(3660));
        assert_eq!(pause(k + 60, &[game(T, Phase::First, 0)], 90), Some(300));
        // Few requests left: slower. None left, or all games over: stop.
        assert!(pause(k + 60, &[game(T, Phase::First, 0)], 20).unwrap() > 600);
        assert_eq!(pause(k + 60, &[game(T, Phase::First, 0)], RESERVE), None);
        assert_eq!(pause(k + 60, &[game(T, Phase::Over, 4), game(T, Phase::Off, 0)], 90), None);
        assert_eq!(pause(k + 5 * 3600, &[game(T, Phase::Second, 2)], 90), None);
    }

    /// Plays a whole Sunday with five games through and counts the requests.
    #[test]
    fn a_full_sunday_stays_within_the_free_plan() {
        let day = "2026-12-20";
        let kick = ["11:30", "14:00", "14:00", "17:00", "19:45"];
        let homes = ["AS Roma", "Lazio", "Torino", "AC Milan", "Inter"];
        let clock = Rc::new(Cell::new(seconds("2026-12-20T09:47:00Z").unwrap()));
        let used = Rc::new(Cell::new(0u32));
        let shown = RefCell::new(Vec::<Live>::new());
        let mut old = None;
        for _shift in 0..3 {
            let (c, u) = (clock.clone(), used.clone());
            let send = move |path: &str, _: &[(&str, &str)]| {
                u.set(u.get() + 1);
                let body = if path.starts_with("/statistics") { json!([]) } else {
                    json!({"data": (0..5).map(|i| {
                        let date = format!("{day}T{}:00.000Z", kick[i]);
                        let t = c.get() as i64 - seconds(&date).unwrap() as i64;
                        let (state, minute) = match t / 60 { ..0 => ("Not started", None), m @ 0..47 => ("First half", Some(m as u32)), 47..62 => ("Half time", None), m @ 62..112 => ("Second half", Some(m as u32 - 17)), _ => ("Finished", Some(90)) };
                        row(homes[i], "Como", &date, state, minute, Some("1 - 0"))
                    }).collect::<Vec<_>>()})
                };
                Ok(Answer { status: 200, left: Some(100 - u.get()), body: body.to_string().into_bytes() })
            };
            let mut api = Api { send: Box::new(send), left: 100 };
            watch(&mut api, old.clone(), &|| clock.get(), &|d| clock.set(clock.get() + d.as_secs()), &|l| { shown.borrow_mut().push(l.clone()); Ok(()) }).unwrap();
            old = shown.borrow().last().cloned();
        }
        let last = old.unwrap();
        assert!(last.games.iter().all(|g| g.phase == Phase::Over && g.looks == 4), "{last:?}");
        assert!(used.get() <= 100 - RESERVE, "{} requests", used.get());
        // While a game is on, the score is never older than a quarter of an hour.
        let times: Vec<(u64, bool)> = shown.borrow().iter().map(|l| (seconds(&l.at).unwrap(), l.games.iter().any(|g| g.phase.playing()))).collect();
        assert!(times.windows(2).filter(|w| w[0].1).all(|w| w[1].0 - w[0].0 <= 900), "{times:?}");
    }

    #[test]
    fn missing_statistics_come_newest_first_and_stop_in_time() {
        let asked = Rc::new(RefCell::new(vec![]));
        let log = asked.clone();
        let send = move |path: &str, _: &[(&str, &str)]| {
            log.borrow_mut().push(path.to_string());
            let mut a = row("AS Roma", "Juventus", "2026-12-19T19:45:00.000Z", "Finished", Some(90), Some("1 - 1"));
            a["id"] = json!(1);
            let mut b = row("Inter", "Como", "2026-11-08T19:45:00.000Z", "Finished", Some(90), Some("2 - 0"));
            b["id"] = json!(2);
            let body = if path == "/matches" { json!({"data": [b, a], "pagination": {"totalCount": 2}}) } else {
                json!(["AS Roma", "Juventus", "Inter", "Como"].map(|n| json!({"team": {"name": n}, "statistics": [{"value": 3, "displayName": "Corners"}]})))
            };
            Ok(Answer { status: 200, left: Some(if path == "/matches" { 10 } else { RESERVE }), body: body.to_string().into_bytes() })
        };
        let mut api = Api { send: Box::new(send), left: 100 };
        let mut stats = Statistics::default();
        let played = [("2026-11-08".to_string(), "INT-COM".to_string()), ("2026-12-19".into(), "ROM-JUV".into())];
        assert_eq!(complete(&mut api, &mut stats, &played, seconds("2026-12-22T10:00:00Z").unwrap()).unwrap(), 1);
        assert_eq!(*asked.borrow(), ["/matches", "/statistics/1"]);
        assert_eq!(stats.games["ROM-JUV"]["corners"], (3., 3.));
        assert_eq!(stats.kickoffs.len(), 2);
        // Another game today: not a single request.
        stats.kickoffs.insert("TOR-LAZ".into(), "2026-12-22T17:00:00.000Z".into());
        assert_eq!(complete(&mut api, &mut stats, &played, seconds("2026-12-22T12:00:00Z").unwrap()).unwrap(), 0);
        assert_eq!(asked.borrow().len(), 2);
    }

    #[test]
    fn a_refused_key_is_not_tried_again() {
        let n = Rc::new(Cell::new(0));
        let m = n.clone();
        let mut api = Api { send: Box::new(move |_, _| { m.set(m.get() + 1); Ok(Answer { status: 401, left: None, body: vec![] }) }), left: 100 };
        assert!(api.day("2026-12-20").unwrap_err().to_string().contains("refused"));
        assert_eq!(n.get(), 1);
    }
}
