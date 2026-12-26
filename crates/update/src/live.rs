//! Live scores and match statistics from Highlightly. The free plan allows 100 requests a day, so every request counts.
use crate::{Result, iso};
use model::{live::*, players::key};
use serde_json::Value;
use std::{collections::{BTreeMap, BTreeSet}, path::Path, time::Duration};

const BASE: &str = "https://soccer.highlightly.net";
const SEASON: &str = "2026";
/// Requests that are never used, so that a manual run still works.
const RESERVE: u32 = 8;
/// A job on GitHub may last six hours.
const SHIFT: u64 = 345 * 60;
/// From kick-off to the final whistle, with added time.
const GAME: u64 = 115 * 60;
const LOOKS: u32 = 4;

/// A competition as Highlightly knows it.
pub struct Feed {
    pub number: &'static str,
    /// Id and name of every club.
    pub clubs: Vec<(&'static str, &'static str)>,
    /// Clubs whose appearances are counted from line-ups, because no table lists them.
    pub counted: Vec<&'static str>,
}

impl Feed {
    /// "1899 Hoffenheim" and "FC Koln" contain the names used here, "Bayern Munich" only the first word.
    fn club(&self, name: &str) -> Option<&'static str> {
        let name = key(name);
        let whole = self.clubs.iter().find(|c| name.contains(&key(c.1)));
        let mut first = self.clubs.iter().filter(|c| c.1.split(' ').next().is_some_and(|w| w.len() > 4 && name.contains(&key(w))));
        whole.or_else(|| first.next().filter(|_| first.next().is_none())).map(|c| c.0)
    }
}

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
                        429 => {
                            self.left = 0;
                            return Err("no requests left today".into());
                        }
                        401 | 403 => return Err(format!("{path}: the key was refused ({})", a.status).into()),
                        s if s < 500 => return Err(format!("{path}: status {s}").into()),
                        s => reason = format!("status {s}"),
                    }
                }
            }
        }
        Err(format!("{path}: {reason}").into())
    }

    fn day(&mut self, feed: &Feed, date: &str) -> Result<Vec<(u64, LiveGame)>> {
        let page = self.get("/matches", &[("date", date), ("leagueId", feed.number), ("season", SEASON)])?;
        Ok(page.iter().flat_map(|p| games(feed, &p["data"])).collect())
    }

    fn season(&mut self, feed: &Feed) -> Result<Vec<(u64, LiveGame)>> {
        let mut all = vec![];
        for offset in ["0", "100", "200", "300"] {
            let Some(page) = self.get("/matches", &[("leagueId", feed.number), ("season", SEASON), ("limit", "100"), ("offset", offset)])? else { break };
            all.extend(games(feed, &page["data"]));
            if page["pagination"]["totalCount"].as_u64().unwrap_or(0) <= offset.parse::<u64>()? + 100 {
                break;
            }
        }
        Ok(all)
    }

    fn figures(&mut self, feed: &Feed, number: u64, id: &str) -> Result<Figures> {
        Ok(self.get(&format!("/statistics/{number}"), &[])?.map(|v| figures(feed, &v, id)).unwrap_or_default())
    }

    /// Statistics and cards with one request. The players of both sides cost a second one.
    fn details(&mut self, feed: &Feed, number: u64, id: &str, counted: bool) -> Result<Details> {
        let Some(game) = self.get(&format!("/matches/{number}"), &[])? else { return Ok(Details::default()) };
        let game = &game[0];
        let mut found = Details { figures: figures(feed, &game["statistics"], id), cards: cards(feed, &game["events"]), lineups: None };
        if found.figures.is_empty() {
            found.figures = self.figures(feed, number, id)?;
        }
        if counted {
            let lineups = self.get(&format!("/lineups/{number}"), &[])?.unwrap_or_default();
            found.lineups = appearances(feed, &game["events"], &lineups, id);
        }
        Ok(found)
    }
}

/// What is known about a finished game.
#[derive(Default)]
struct Details {
    figures: Figures,
    cards: Vec<Card>,
    lineups: Option<Appearances>,
}

fn cards(feed: &Feed, events: &Value) -> Vec<Card> {
    events.as_array().into_iter().flatten().filter_map(|e| {
        let kind = e["type"].as_str()?.to_lowercase();
        let red = kind.contains("red card");
        (red || kind.contains("yellow card")).then_some(())?;
        Some(Card { club: feed.club(e["team"]["name"].as_str()?)?.into(), player: e["player"].as_str()?.into(), red })
    }).collect()
}

/// The last finished game of every club. Only its cards can mean a ban for the next one.
fn latest(played: &[(String, String)]) -> BTreeSet<&String> {
    let mut last = BTreeMap::<&str, &(String, String)>::new();
    for game in played {
        for club in game.1.split('-') {
            let seen = last.entry(club).or_insert(game);
            *seen = (*seen).max(game);
        }
    }
    last.into_values().map(|g| &g.1).collect()
}

/// Starters and the players who came on. None unless both sides are complete.
fn appearances(feed: &Feed, events: &Value, lineups: &Value, id: &str) -> Option<Appearances> {
    let side = |club: &str, team: &Value| -> Option<Vec<String>> {
        let mut out: Vec<String> = team["initialLineup"].as_array()?.iter().flat_map(|line| line.as_array().into_iter().flatten()).filter_map(|p| Some(p["name"].as_str()?.into())).collect();
        if out.len() != 11 {
            return None;
        }
        let changes = events.as_array()?.iter().filter(|e| e["type"] == "Substitution" && e["team"]["name"].as_str().and_then(|n| feed.club(n)) == Some(club));
        // "substituted" is the player who comes on, "player" the one who goes.
        out.extend(changes.filter_map(|e| Some(e["substituted"].as_str()?.to_string())));
        Some(out)
    };
    let (home, away) = id.split_once('-')?;
    Some((side(home, &lineups["homeTeam"])?, side(away, &lineups["awayTeam"])?))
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
fn games(feed: &Feed, list: &Value) -> Vec<(u64, LiveGame)> {
    let read = |m: &Value| -> Option<(u64, LiveGame)> {
        let side = |k: &str| feed.club(m[k]["name"].as_str()?);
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
fn figures(feed: &Feed, list: &Value, id: &str) -> Figures {
    let side = |id: &str| -> BTreeMap<String, f64> {
        let team = list.as_array().into_iter().flatten().find(|t| t["team"]["name"].as_str().and_then(|n| feed.club(n)) == Some(id));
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
pub(crate) fn seconds(text: &str) -> Option<u64> {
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
pub fn watch(api: &mut Api, feed: &Feed, old: Option<Live>, clock: &dyn Fn() -> u64, sleep: &dyn Fn(Duration), publish: &dyn Fn(&Live) -> Result<()>) -> Result<()> {
    let end = clock() + SHIFT;
    let today = iso(clock())[..10].to_string();
    let mut known: Vec<LiveGame> = old.map(|l| l.games).unwrap_or_default();
    let mut failures = 0;
    loop {
        match api.day(feed, &today) {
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
                        match api.figures(feed, *number, &g.id) {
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
            // Nothing is broken when the daily requests are used up. The next day brings new ones.
            Err(e) if api.left == 0 => {
                println!("::warning::{e}");
                return Ok(());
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

/// Whether games of today still need the requests. The known kick-offs tell without asking.
pub fn busy(stats: &Statistics, now: u64) -> bool {
    stats.kickoffs.values().filter(|k| k.get(..10) == iso(now).get(..10)).filter_map(|k| seconds(k)).any(|k| now < k + 3 * 3600)
}

/// Fetches statistics, cards and line-ups that finished games still lack, the newest first.
pub fn complete(api: &mut Api, feed: &Feed, stats: &mut Statistics, played: &[(String, String)], now: u64) -> Result<usize> {
    let counted = |id: &str| id.split('-').any(|c| feed.counted.contains(&c));
    let latest = latest(played);
    stats.cards.retain(|id, _| latest.contains(id));
    let missing: Vec<&String> = {
        let lacks = |id: &String| !stats.games.contains_key(id) || counted(id) && !stats.lineups.contains_key(id) || latest.contains(id) && !stats.cards.contains_key(id);
        let mut m: Vec<_> = played.iter().filter(|(_, id)| lacks(id)).collect();
        // Line-ups first: without them a club has no numbers for its players at all.
        m.sort_by(|a, b| (counted(&b.1), b).cmp(&(counted(&a.1), a)));
        m.into_iter().map(|p| &p.1).collect()
    };
    let old = seconds(&format!("{}T00:00:00Z", stats.listed)).is_none_or(|s| now >= s + 3 * 86_400);
    if !old && (missing.is_empty() || busy(stats, now)) {
        return Ok(0);
    }
    if api.left <= RESERVE {
        return Ok(0);
    }
    let all = api.season(feed)?;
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
        match api.details(feed, *number, id, counted(id)) {
            Ok(found) => {
                if found.figures.is_empty() && found.lineups.is_none() {
                    println!("{id}: no statistics yet");
                    continue;
                }
                if !found.figures.is_empty() {
                    stats.games.insert(id.clone(), found.figures);
                }
                if latest.contains(id) {
                    stats.cards.insert(id.clone(), found.cards);
                }
                stats.lineups.extend(found.lineups.map(|w| (id.clone(), w)));
                added += 1;
            }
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
    use crate::clubs::CLUBS;
    use serde_json::json;
    use std::{cell::{Cell, RefCell}, rc::Rc};

    fn italy() -> Feed {
        Feed { number: "115669", clubs: CLUBS.iter().map(|c| (c.id, c.name)).collect(), counted: vec![] }
    }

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
        let found = games(&italy(), &list);
        assert_eq!(found.len(), 1);
        let g = &found[0].1;
        assert_eq!((g.id.as_str(), g.phase, g.minute, g.score), ("ROM-JUV", Phase::Second, Some(63), Some((2, 1))));
        assert!(CLUBS.iter().all(|c| italy().club(c.name) == Some(c.id)));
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
        let f = figures(&italy(), &list, "ROM-JUV");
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

    #[test]
    fn used_up_requests_are_no_failure() {
        let watch = |status: u16| {
            let mut api = Api { send: Box::new(move |_, _| Ok(Answer { status, left: None, body: vec![] })), left: 100 };
            super::watch(&mut api, &italy(), None, &|| seconds(T).unwrap(), &|_| (), &|_| Ok(()))
        };
        assert!(watch(429).is_ok());
        assert!(watch(403).is_err());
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
            watch(&mut api, &italy(), old.clone(), &|| clock.get(), &|d| clock.set(clock.get() + d.as_secs()), &|l| { shown.borrow_mut().push(l.clone()); Ok(()) }).unwrap();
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
                let corners = ["AS Roma", "Juventus", "Inter", "Como"].map(|n| json!({"team": {"name": n}, "statistics": [{"value": 3, "displayName": "Corners"}]}));
                json!([{
                    "statistics": corners,
                    "events": [
                        {"type": "Yellow Card", "team": {"name": "AS Roma"}, "player": "B. Cristante", "time": "31"},
                        {"type": "Goal", "team": {"name": "AS Roma"}, "player": "P. Dybala", "time": "40"},
                        {"type": "Red Card", "team": {"name": "Juventus"}, "player": "Bremer", "time": "88"},
                    ],
                }])
            };
            Ok(Answer { status: 200, left: Some(if path == "/matches" { 10 } else { RESERVE }), body: body.to_string().into_bytes() })
        };
        let mut api = Api { send: Box::new(send), left: 100 };
        let mut stats = Statistics::default();
        let played = [("2026-11-08".to_string(), "INT-COM".to_string()), ("2026-12-19".into(), "ROM-JUV".into())];
        assert_eq!(complete(&mut api, &italy(), &mut stats, &played, seconds("2026-12-22T10:00:00Z").unwrap()).unwrap(), 1);
        assert_eq!(*asked.borrow(), ["/matches", "/matches/1"]);
        assert_eq!(stats.games["ROM-JUV"]["corners"], (3., 3.));
        assert_eq!(stats.kickoffs.len(), 2);
        let cards: Vec<_> = stats.cards["ROM-JUV"].iter().map(|c| (c.club.as_str(), c.player.as_str(), c.red)).collect();
        assert_eq!(cards, [("ROM", "B. Cristante", false), ("JUV", "Bremer", true)]);
        // Another game today: not a single request.
        stats.kickoffs.insert("TOR-LAZ".into(), "2026-12-22T17:00:00.000Z".into());
        assert_eq!(complete(&mut api, &italy(), &mut stats, &played, seconds("2026-12-22T12:00:00Z").unwrap()).unwrap(), 0);
        assert_eq!(asked.borrow().len(), 2);
    }

    #[test]
    fn only_the_last_game_of_a_club_counts() {
        let played = [("2026-12-20", "INT-COM"), ("2026-12-13", "COM-ROM"), ("2026-12-06", "INT-ROM")].map(|(d, id)| (d.to_string(), id.to_string()));
        assert_eq!(latest(&played).into_iter().collect::<Vec<_>>(), ["COM-ROM", "INT-COM"]);
    }

    #[test]
    fn a_refused_key_is_not_tried_again() {
        let n = Rc::new(Cell::new(0));
        let m = n.clone();
        let mut api = Api { send: Box::new(move |_, _| { m.set(m.get() + 1); Ok(Answer { status: 401, left: None, body: vec![] }) }), left: 100 };
        assert!(api.day(&italy(), "2026-12-20").unwrap_err().to_string().contains("refused"));
        assert_eq!(n.get(), 1);
    }

    #[test]
    fn everyone_who_played_is_counted() {
        let feed = Feed { number: "1", clubs: crate::leagues::GERMANY.clubs.iter().map(|c| (c.id, c.name)).collect(), counted: vec!["TSG"] };
        for (name, id) in [("1899 Hoffenheim", "TSG"), ("Bayern Munich", "FCB"), ("FC Koln", "KOE"), ("Union Berlin", "FCU"), ("Borussia Monchengladbach", "BMG"), ("Borussia Dortmund", "BVB"), ("FSV Mainz 05", "M05")] {
            assert_eq!(feed.club(name), Some(id));
        }
        let england = Feed { number: "1", clubs: crate::leagues::ENGLAND.clubs.iter().map(|c| (c.id, c.name)).collect(), counted: vec![] };
        assert_eq!([england.club("Manchester United"), england.club("Manchester City"), england.club("Hertha")], [Some("MUN"), Some("MCI"), None]);
        let eleven = |p: &str| json!({"initialLineup": [[{"name": format!("{p}0")}], (1..11).map(|i| json!({"name": format!("{p}{i}")})).collect::<Vec<_>>()]});
        let events = json!([{"type": "Substitution", "team": {"name": "1899 Hoffenheim"}, "player": "H3", "substituted": "New Man"}, {"type": "Goal", "team": {"name": "FC Koln"}, "player": "A1"}]);
        let lineups = json!({"homeTeam": eleven("H"), "awayTeam": eleven("A")});
        let (home, away) = appearances(&feed, &events, &lineups, "TSG-KOE").unwrap();
        assert_eq!((home.len(), home[11].as_str(), away.len()), (12, "New Man", 11));
        assert!(appearances(&feed, &events, &json!({"homeTeam": eleven("H")}), "TSG-KOE").is_none());
    }
}
