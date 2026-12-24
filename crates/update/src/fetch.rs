//! Loads the source pages, politely and with a bounded number of retries.
use crate::{Result, abroad, clubs, leagues, spain};
use serde_json::Value;
use std::{collections::{BTreeMap, BTreeSet}, path::Path, time::Duration};

const AGENT: &str = "football-forecast-updater/2.0 (open-source static site)";
pub const IT: &str = "https://it.wikipedia.org/w/api.php";
pub const EN: &str = "https://en.wikipedia.org/w/api.php";
/// The longest pause in seconds that a server may ask for.
const PATIENCE: u64 = 120;

pub struct Reply {
    pub status: u16,
    /// The header as it was sent: seconds or a date.
    pub retry_after: Option<String>,
    pub body: Vec<u8>,
}

type Params = Vec<(String, String)>;

/// How requests leave the program. Tests replace both parts.
pub struct Web {
    pub send: Box<dyn Fn(&str, &Params) -> std::result::Result<Reply, String>>,
    pub sleep: Box<dyn Fn(Duration)>,
}

impl Web {
    pub fn new() -> Web {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(120)))
            .http_status_as_error(false)
            .user_agent(AGENT)
            .tls_config(ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls).root_certs(ureq::tls::RootCerts::PlatformVerifier).build())
            .build().into();
        let send = move |url: &str, params: &Params| {
            let reply = if params.is_empty() { agent.get(url).call() } else { agent.post(url).send_form(params.iter().map(|(k, v)| (k, v))) };
            let mut reply = reply.map_err(|e| e.to_string())?;
            let retry_after = reply.headers().get("retry-after").map(|h| String::from_utf8_lossy(h.as_bytes()).into_owned());
            let body = reply.body_mut().with_config().limit(64 << 20).read_to_vec().map_err(|e| e.to_string())?;
            Ok(Reply { status: reply.status().as_u16(), retry_after, body })
        };
        Web { send: Box::new(send), sleep: Box::new(std::thread::sleep) }
    }

    /// A page without parameters, or a MediaWiki query with them.
    pub fn json(&self, url: &str, params: &[(String, String)]) -> Result<Value> {
        let mut form = params.to_vec();
        if !form.is_empty() {
            form.extend([("format", "json"), ("formatversion", "2"), ("maxlag", "5")].map(|(k, v)| (k.into(), v.into())));
        }
        let mut reason = String::new();
        for attempt in 0..3 {
            let mut wait = None;
            match (self.send)(url, &form) {
                Err(e) => reason = e,
                Ok(r) if r.status == 429 || r.status >= 500 => (reason, wait) = (format!("status {}", r.status), r.retry_after),
                Ok(r) if r.status != 200 => return Err(format!("{url}: status {}", r.status).into()),
                Ok(r) => {
                    let payload: Value = serde_json::from_slice(&r.body).map_err(|e| format!("{url}: {e}"))?;
                    match payload["error"]["code"].as_str() {
                        None if payload.get("error").is_none() => return Ok(payload),
                        Some(code @ ("maxlag" | "ratelimited" | "readonly")) => (reason, wait) = (code.into(), r.retry_after),
                        _ => return Err(format!("{url}: {}", payload["error"]).into()),
                    }
                }
            }
            if attempt < 2 {
                let seconds = match wait {
                    None => 1 << attempt,
                    Some(text) => text.trim().parse().ok().filter(|s| *s <= PATIENCE).ok_or_else(|| format!("{url}: {reason}, gave up because the server asks to retry after '{text}'"))?,
                };
                (self.sleep)(Duration::from_secs(seconds));
            }
        }
        Err(format!("{url}: failed after three attempts: {reason}").into())
    }
}

pub fn params(list: &[(&str, &str)]) -> Params {
    list.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

/// Adds the continuation marks of a partial answer. Returns whether there are any.
pub fn follow(form: &mut Params, payload: &Value) -> bool {
    let Some(marks) = payload["continue"].as_object() else { return false };
    for (k, v) in marks {
        let v = v.as_str().map_or_else(|| v.to_string(), String::from);
        match form.iter_mut().find(|p| p.0 == *k) {
            Some(old) => old.1 = v,
            None => form.push((k.clone(), v)),
        }
    }
    true
}

pub struct Page {
    pub title: String,
    pub timestamp: Option<String>,
    pub text: String,
}

fn page_of(p: &Value) -> Page {
    let rev = &p["revisions"][0];
    let text = |v: &Value| v.as_str().map(String::from);
    Page { title: text(&p["title"]).unwrap_or_default(), timestamp: text(&rev["timestamp"]), text: text(&rev["slots"]["main"]["content"]).unwrap_or_default() }
}

fn pages_of(payload: &Value) -> impl Iterator<Item = &Value> {
    payload["query"]["pages"].as_array().into_iter().flatten()
}

/// Every requested article. A missing or renamed one is an error.
pub fn italian(web: &Web, titles: &[String]) -> Result<Vec<Page>> {
    let mut pages: BTreeMap<String, Page> = BTreeMap::new();
    loop {
        let pending: Vec<&str> = titles.iter().filter(|t| !pages.contains_key(*t)).map(String::as_str).collect();
        if pending.is_empty() {
            return Ok(pages.into_values().collect());
        }
        let before = pages.len();
        let mut form = params(&[("action", "query"), ("prop", "revisions"), ("rvprop", "content|timestamp"), ("rvslots", "main"), ("titles", &pending.join("|"))]);
        for step in 0.. {
            let payload = web.json(IT, &form)?;
            for p in pages_of(&payload) {
                let page = page_of(p);
                if !titles.contains(&page.title) || p.get("missing").is_some() {
                    return Err(format!("Unexpected or missing Italian page: {}", page.title).into());
                }
                if p["revisions"][0]["slots"]["main"].get("content").is_some() {
                    pages.insert(page.title.clone(), page);
                }
            }
            if !follow(&mut form, &payload) {
                break;
            }
            if step == 50 {
                return Err("Endless MediaWiki continuation".into());
            }
        }
        if pages.len() == before {
            return Err(format!("Truncated Italian batch: {pending:?}").into());
        }
    }
}

pub struct League {
    pub title: String,
    pub revision: u64,
    pub timestamp: Option<String>,
    pub text: String,
}

pub struct Feed {
    pub season: String,
    pub tier: u8,
    pub url: String,
    pub data: Value,
}

pub struct Inputs {
    pub pages: Vec<Page>,
    pub league: League,
    pub feeds: Vec<Feed>,
}

/// Reads the saved sample when `cache` is given, the live sources otherwise.
pub fn load(web: &Web, cache: Option<&Path>) -> Result<Inputs> {
    let saved = |dir: &Path, name: &str| -> Result<Value> {
        let data: Value = serde_json::from_slice(&std::fs::read(dir.join(format!("{name}.json")))?)?;
        if data.get("error").is_some() || data.get("continue").is_some() {
            return Err(format!("Incomplete saved response: {name}").into());
        }
        Ok(data)
    };
    let (pages, league) = if let Some(dir) = cache {
        let mut pages = vec![];
        for season in ["2025-26", "2026-27"] {
            pages.extend(pages_of(&saved(dir, &format!("it_clubs_{season}"))?).map(page_of));
        }
        let p = &saved(dir, "en_league_2026-27")?["parse"];
        let text = |k: &str| p[k].as_str().map(String::from);
        (pages, League { title: text("title").ok_or("no league title")?, revision: p["revid"].as_u64().ok_or("no league revision")?, timestamp: text("revisionTimestamp"), text: text("wikitext").ok_or("no league text")? })
    } else {
        let titles: Vec<String> = clubs::prior_pages().into_iter().chain(clubs::current_pages()).map(|p| p.1).collect();
        let pages = italian(web, &titles)?;
        let payload = web.json(EN, &params(&[("action", "query"), ("titles", "2026–27 Serie A"), ("prop", "revisions"), ("rvslots", "main"), ("rvprop", "ids|timestamp|content"), ("redirects", "1")]))?;
        let p = &payload["query"]["pages"][0];
        let revision = p["revisions"][0]["revid"].as_u64().ok_or("no English league page")?;
        if payload.get("continue").is_some() {
            return Err("Incomplete English league revision".into());
        }
        let page = page_of(p);
        (pages, League { title: page.title, revision, timestamp: page.timestamp, text: page.text })
    };
    let mut feeds = vec![];
    for year in 2021..=2026 {
        for tier in [1, 2] {
            if tier == 2 && !(2024..=2025).contains(&year) {
                continue;
            }
            let season = format!("{year}-{}", (year + 1) % 100);
            let url = format!("https://raw.githubusercontent.com/openfootball/football.json/master/{season}/it.{tier}.json");
            let data = match cache {
                Some(dir) => saved(dir, &format!("openfootball_it{tier}_{season}"))?,
                None => web.json(&url, &[])?,
            };
            feeds.push(Feed { season, tier, url, data });
        }
    }
    Ok(Inputs { pages, league, feeds })
}

/// The sources of a league abroad. Last season's articles are only read for clubs that are not in `known`.
/// `cache` keeps answers in a folder, for work on the reader.
pub fn abroad(web: &Web, league: &leagues::League, known: &BTreeSet<String>, cache: Option<&Path>) -> Result<abroad::Inputs> {
    let get = |name: &str, load: &dyn Fn() -> Result<Value>| -> Result<Value> {
        let Some(path) = cache.map(|c| c.join(format!("{}-{name}.json", league.rules.id))) else { return load() };
        if path.exists() {
            return Ok(serde_json::from_slice(&std::fs::read(path)?)?);
        }
        let value = load()?;
        std::fs::write(path, serde_json::to_vec(&value)?)?;
        Ok(value)
    };
    let mut past = vec![];
    for year in 2021..=2025 {
        let season = format!("{year}-{}", (year + 1) % 100);
        let data = get(&season, &|| web.json(&abroad::past_url(&season, league.past), &[]))?;
        past.push((season, data));
    }
    let missing = league.articles().iter().any(|(id, now, _)| !now && !known.contains(*id));
    let below = if missing { Some(get("below", &|| web.json(&abroad::past_url("2025-26", league.below_past), &[]))?) } else { None };
    let titles: Vec<String> = league.articles().into_iter().filter(|(id, now, _)| *now || !known.contains(*id)).map(|a| a.2).chain(league.squads.iter().map(|s| s.1.to_string()))
        .chain(league.feed.is_none().then(|| spain::ARTICLE.to_string())).collect();
    let pages = get("pages", &|| Ok(Value::Array(titles.chunks(12).map(|part| english(web, part)).collect::<Result<Vec<_>>>()?.into_iter().flatten().collect())))?;
    let pages = pages.as_array().into_iter().flatten().map(|p| Page { title: p["title"].as_str().unwrap_or_default().into(), timestamp: p["timestamp"].as_str().map(String::from), text: p["text"].as_str().unwrap_or_default().into() }).collect::<Vec<_>>();
    let matches = get("matches", &|| match league.feed {
        Some(feed) => web.json(&format!("https://api.openligadb.de/getmatchdata/{feed}/2026"), &[]),
        None => {
            let table = english(web, &[spain::TABLE.into()])?;
            let table = table.first().and_then(|p| p["text"].as_str()).ok_or("no table of La Liga")?;
            let article = italian(web, &[spain::CALENDAR.into()])?;
            let told = league.articles().into_iter().filter(|a| a.1).filter_map(|(id, _, title)| {
                let page = pages.iter().find(|p: &&Page| p.title == title)?;
                Some((id.into(), crate::english::match_boxes(&page.text).into_iter().map(|b| (b.date, b.score)).collect()))
            }).collect();
            spain::matches(league, &web.json(spain::FIXTURES, &[])?, table, &article[0].text, &told, &crate::iso(crate::now())[..10])
        }
    })?;
    Ok(abroad::Inputs { matches, past, below, pages })
}

/// English articles under the requested titles. Missing ones are left out.
fn english(web: &Web, titles: &[String]) -> Result<Vec<Value>> {
    let mut form = params(&[("action", "query"), ("prop", "revisions"), ("rvprop", "content|timestamp"), ("rvslots", "main"), ("redirects", "1"), ("titles", &titles.join("|"))]);
    let (mut found, mut moved) = (BTreeMap::new(), BTreeMap::new());
    for _ in 0..20 {
        let payload = web.json(EN, &form)?;
        for m in payload["query"]["redirects"].as_array().into_iter().flatten() {
            moved.insert(m["to"].as_str().unwrap_or_default().to_string(), m["from"].as_str().unwrap_or_default().to_string());
        }
        found.extend(pages_of(&payload).map(page_of).filter(|p| !p.text.is_empty()).map(|p| (p.title.clone(), p)));
        if !follow(&mut form, &payload) {
            break;
        }
    }
    Ok(found.into_values().map(|p| serde_json::json!({"title": moved.get(&p.title).unwrap_or(&p.title), "timestamp": p.timestamp, "text": p.text})).collect())
}

/// Lead texts of player articles by requested title. Missing ones are normal for young players.
pub fn biographies(web: &Web, wiki: &str, titles: &[String]) -> Result<BTreeMap<String, String>> {
    let mut found = BTreeMap::new();
    for part in titles.chunks(50) {
        let mut form = params(&[("action", "query"), ("prop", "revisions"), ("rvprop", "content"), ("rvslots", "main"), ("rvsection", "0"), ("redirects", "1"), ("titles", &part.join("|"))]);
        let (mut pages, mut moved) = (BTreeMap::new(), BTreeMap::new());
        for step in 0..12 {
            let payload = web.json(wiki, &form)?;
            for m in ["normalized", "redirects"].iter().filter_map(|s| payload["query"][s].as_array()).flatten() {
                moved.insert(m["from"].as_str().unwrap_or_default().to_string(), m["to"].as_str().unwrap_or_default().to_string());
            }
            pages.extend(pages_of(&payload).map(page_of).filter(|p| !p.text.is_empty()).map(|p| (p.title, p.text)));
            if !follow(&mut form, &payload) {
                break;
            }
            if step == 11 { return Err("Incomplete biography batch".into()); }
        }
        for title in part {
            let end = (0..3).fold(title, |t, _| moved.get(t).unwrap_or(t));
            if let Some(text) = pages.get(end) {
                found.insert(title.clone(), text.clone());
            }
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::{cell::RefCell, rc::Rc};

    type Log<T> = Rc<RefCell<Vec<T>>>;

    fn scripted(mut replies: Vec<(u16, Option<&'static str>, Value)>) -> (Web, Log<Params>, Log<u64>) {
        replies.reverse();
        let (replies, sent, slept) = (RefCell::new(replies), Log::default(), Log::default());
        let (a, b) = (sent.clone(), slept.clone());
        let send = move |_: &str, p: &Params| {
            a.borrow_mut().push(p.clone());
            let (status, retry_after, body) = replies.borrow_mut().pop().expect("no more requests");
            Ok(Reply { status, retry_after: retry_after.map(String::from), body: body.to_string().into_bytes() })
        };
        (Web { send: Box::new(send), sleep: Box::new(move |d| b.borrow_mut().push(d.as_secs())) }, sent, slept)
    }

    #[test]
    fn waits_as_long_as_the_server_asks() {
        let (web, sent, slept) = scripted(vec![(429, Some("120"), json!({})), (200, Some("9"), json!({"error": {"code": "maxlag"}})), (200, None, json!({"ok": true}))]);
        assert_eq!(web.json(IT, &params(&[("action", "query")])).unwrap(), json!({"ok": true}));
        assert_eq!(*slept.borrow(), [120, 9]);
        assert!(sent.borrow().iter().all(|p| p.contains(&("maxlag".into(), "5".into()))));
    }

    #[test]
    fn gives_up_when_the_pause_is_too_long_or_a_date() {
        for text in ["121", "Wed, 23 Dec 2026 07:28:00 GMT"] {
            let (web, sent, slept) = scripted(vec![(429, Some(text), json!({}))]);
            assert!(web.json(IT, &[]).unwrap_err().to_string().contains(text));
            assert!(sent.borrow().len() == 1 && slept.borrow().is_empty());
        }
    }

    #[test]
    fn gives_up_after_three_attempts_and_at_once_on_a_real_error() {
        let busy = || (200, None, json!({"error": {"code": "maxlag"}}));
        let (web, _, slept) = scripted(vec![busy(), busy(), busy()]);
        assert!(web.json(IT, &[]).unwrap_err().to_string().contains("three attempts"));
        assert_eq!(*slept.borrow(), [1, 2]);
        let (web, sent, _) = scripted(vec![(200, None, json!({"error": {"code": "badvalue"}}))]);
        assert!(web.json(IT, &[]).unwrap_err().to_string().contains("badvalue"));
        assert_eq!(sent.borrow().len(), 1);
    }

    #[test]
    fn biography_batches_keep_requested_titles() {
        let page = json!({"title":"Final title","revisions":[{"slots":{"main":{"content":"lead"}}}]});
        let response = json!({"query":{"normalized":[{"from":"old_title","to":"Old title"}],"redirects":[{"from":"Old title","to":"Final title"}],"pages":[page]}});
        let (web, sent, _) = scripted(vec![(200, None, response), (200, None, json!({"query":{"pages":[]}}))]);
        let titles: Vec<_> = std::iter::once("old_title".to_string()).chain((0..50).map(|n| format!("Player {n}"))).collect();
        let texts = biographies(&web, EN, &titles).unwrap();
        assert_eq!(texts.get("old_title").map(String::as_str), Some("lead"));
        let sizes: Vec<_> = sent.borrow().iter().map(|p| p.iter().find(|(k, _)| k == "titles").unwrap().1.split('|').count()).collect();
        assert_eq!(sizes, [50, 1]);
    }

    #[test]
    fn follows_partial_answers_and_asks_again_for_missing_texts() {
        let page = |t: &str| json!({"title": t, "revisions": [{"slots": {"main": {"content": "sample"}}}]});
        let (web, sent, _) = scripted(vec![
            (200, None, json!({"query": {"pages": [page("A")]}, "continue": {"continue": "x"}})),
            (200, None, json!({"query": {"pages": [{"title": "B"}]}})),
            (200, None, json!({"query": {"pages": [page("B")]}})),
        ]);
        assert_eq!(italian(&web, &["A".into(), "B".into()]).unwrap().len(), 2);
        let sent = sent.borrow();
        assert!(sent[1].contains(&("continue".into(), "x".into())) && sent[2].contains(&("titles".into(), "B".into())));
    }
}
