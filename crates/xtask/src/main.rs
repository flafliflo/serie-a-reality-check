//! Builds the website into `dist/` and serves it for a local look.
//!   cargo run -p xtask -- build     data, WebAssembly and static files
//!   cargo run -p xtask -- serve     http://localhost:5190
mod pages;

use model::{address::{BASE, LANGUAGES, ORIGIN, Slugs}, glance::glance, rules::{LEAGUES, Rules}, site::*, types::*};
use serde::de::DeserializeOwned;
use std::{fs, io::{Read, Write}, net::TcpListener, path::{Path, PathBuf}, process::Command};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn read<T: DeserializeOwned>(rules: &Rules, name: &str) -> Result<T> {
    let path = format!("data/{}/{name}.json", rules.id);
    let bytes = fs::read(&path).map_err(|e| format!("{path}: {e}"))?;
    Ok(serde_json::from_slice(&bytes).map_err(|e| format!("{path}: {e}"))?)
}

fn read_videos(path: &Path) -> Result<[Map<String>; 2]> {
    #[derive(serde::Deserialize, Default)]
    struct Videos {
        videos: Map<String>,
        #[serde(default, rename = "onlyOnYouTube")]
        elsewhere: Map<String>,
    }
    let Videos { videos, elsewhere } = match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Videos::default(),
        Err(e) => return Err(e.into()),
    };
    for (game, id) in videos.iter().chain(&elsewhere) {
        if id.len() != 11 || !id.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-')) {
            return Err(format!("invalid YouTube id for {game}").into());
        }
    }
    Ok([videos, elsewhere])
}

/// Where the goals are in the videos: game, then minute with h (home) or a (away), then first and last second.
fn read_clips(path: &Path) -> Result<Map<Map<(u16, u16)>>> {
    let clips: Map<Map<(u16, u16)>> = if path.exists() { serde_json::from_slice(&fs::read(path)?)? } else { Map::new() };
    match clips.iter().find(|(_, goals)| goals.values().any(|(a, b)| a >= b)) {
        Some((game, _)) => Err(format!("a clip of {game} ends before it starts").into()),
        None => Ok(clips),
    }
}

fn site_data(rules: &Rules) -> Result<(Site, Map<Career>)> {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Stamp {
        generated_at: String,
    }
    let (season, Players { players, .. }, extras): (Season, Players, Extras) = (read(rules, "season")?, read(rules, "players")?, read(rules, "extras")?);
    let Projections { players: mut projections, mut head_to_head, .. } = read(rules, "projections")?;
    if season.teams.len() != rules.clubs || season.matches.len() != rules.matches() {
        return Err(format!("the season data of the {} is incomplete", rules.name).into());
    }
    let folder = Path::new("data").join(rules.id);
    // Written by `update -- stats`. The site works without it.
    let mut extra: model::live::Statistics = if folder.join("statistics.json").exists() { read(rules, "statistics")? } else { Default::default() };
    let clips = read_clips(&folder.join("clips.json"))?;
    let [mut videos, mut elsewhere] = read_videos(&folder.join("videos.json"))?;
    let matches = season.matches.into_iter().map(|m| {
        let score = m.score();
        let scorers = m.scorers.unwrap_or_default();
        let clips = clips.get(&m.id).filter(|_| videos.contains_key(&m.id));
        let goals = [(true, scorers.home), (false, scorers.away)].into_iter().flat_map(|(home, list)| list.into_iter().map(move |g| Goal {
            home,
            clip: clips.and_then(|c| c.get(&format!("{}{}", g.minute, if home { 'h' } else { 'a' })).copied()),
            player: model::players::plain(&g.player).into(),
            minute: g.minute,
            kind: match g.kind.as_str() { "penalty" => GoalKind::Penalty, "ownGoal" => GoalKind::Own, _ => GoalKind::Goal },
        })).collect();
        let kickoff = extra.kickoffs.remove(&m.id).filter(|k| k.get(..10) == Some(m.date.as_str()));
        SiteMatch { video: videos.remove(&m.id), watch: elsewhere.remove(&m.id), figures: extra.games.remove(&m.id).unwrap_or_default(), kickoff, id: m.id, matchday: m.matchday, date: m.date, home: m.home, away: m.away, score, goals }
    }).collect();
    let players = players.into_iter().map(|p| {
        let projection = projections.remove(&p.id).ok_or_else(|| format!("no projection for {}", p.id))?;
        let against = head_to_head.remove(&p.id).unwrap_or_default();
        Ok(SitePlayer { name: p.name, team: p.team_id, position: p.position, left: p.left_club, apps: p.apps, goals: p.goals, conceded: p.conceded, yellow: p.yellow, last: p.last_season, projection, against, id: p.id })
    }).collect::<Result<_>>()?;
    let clubs: std::collections::BTreeSet<String> = season.teams.iter().map(|t| t.id.clone()).collect();
    let past = read::<History>(rules, "history")?.seasons.into_iter().filter(|s| s.competition == rules.name && s.season != season.season).flat_map(|s| s.results)
        .filter(|r| clubs.contains(&r.2) && clubs.contains(&r.3)).map(|(date, _, home, away, x, y)| (date, home, away, x, y)).collect();
    let site = Site {
        competition: rules.id.into(),
        season: season.season,
        updated: read::<Stamp>(rules, "season")?.generated_at,
        teams: season.teams,
        matches,
        players,
        forecast: read(rules, "forecast")?,
        transfers: extras.transfers.into_iter().filter(|t| t.kind != TransferKind::LoanEnd).collect(),
        backtest: read(rules, "backtest")?,
        past,
    };
    Ok((site, extras.careers))
}

/// Short content hash for file names, so browsers can keep files for good.
fn hash(bytes: &[u8]) -> String {
    let h = bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3));
    format!("{h:016x}")
}

fn copy(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let dest = to.join(entry.file_name());
        if entry.file_type()?.is_dir() { copy(&entry.path(), &dest)? } else { fs::copy(entry.path(), dest).map(drop)? }
    }
    Ok(())
}

/// `quick` compiles much faster, but the result is larger and slower.
fn build(quick: bool) -> Result<()> {
    let profile = if quick { "quick" } else { "web" };
    let target = PathBuf::from(std::env::var("CARGO_TARGET_DIR").unwrap_or_else(|_| "target".into()));
    let ok = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
        .args(["build", "-q", "-p", "web", "--profile", profile, "--target", "wasm32-unknown-unknown"]).status()?.success();
    if !ok {
        return Err("the website did not compile".into());
    }
    let dist = Path::new("dist");
    if dist.exists() {
        fs::remove_dir_all(dist)?;
    }
    copy(Path::new("web"), dist)?;
    let store = |name: &str, ext: &str, bytes: &[u8]| -> Result<String> {
        let file = format!("{name}-{}.{ext}", hash(bytes));
        fs::write(dist.join(&file), bytes)?;
        Ok(file)
    };
    let mut bindings = wasm_bindgen_cli_support::Bindgen::new();
    let mut output = bindings.input_path(target.join("wasm32-unknown-unknown").join(profile).join("web.wasm")).web(true)?.typescript(false).generate_output()?;
    let wasm = store("app", "wasm", &output.wasm_mut().emit_wasm())?;
    let js = store("app", "js", output.js().as_bytes())?;
    let css = store("style", "css", &fs::read("web/style.css")?)?;
    fs::remove_file(dist.join("style.css"))?;
    let script = fs::read_to_string("web/opening/opening.js")?;
    if !script.contains("'./libraries.js'") {
        return Err("opening.js does not import its libraries".into());
    }
    let libraries = store("libraries", "js", &fs::read("web/opening/libraries.js")?)?;
    let opening = store("opening", "js", script.replace("./libraries.js", &format!("./{libraries}")).as_bytes())?;
    fs::remove_dir_all(dist.join("opening"))?;

    // Every page knows the files of every competition; the front page is the one without a name.
    let mut files: Map<Map<String>> = Map::new();
    let mut leagues = vec![];
    for rules in LEAGUES {
        let (site, careers) = site_data(rules)?;
        let mut own = Map::from([("season".to_string(), format!("./{}", store(rules.id, "json", &serde_json::to_vec(&site)?)?))]);
        if !careers.is_empty() {
            own.insert("careers".into(), format!("./{}", store(&format!("{}-careers", rules.id), "json", &serde_json::to_vec(&careers)?)?));
        }
        files.insert(rules.id.into(), own);
        let slugs = Slugs::new(&site);
        let glance = glance(&site, &slugs).ok_or_else(|| format!("nothing to show of the {}", rules.name))?;
        leagues.push(pages::League { rules, site, slugs, glance });
    }
    let glances: Vec<&Glance> = leagues.iter().map(|l| &l.glance).collect();
    files.insert(String::new(), Map::from([("season".to_string(), format!("./{}", store("overview", "json", &serde_json::to_vec(&glances)?)?)), ("opening".into(), format!("./{opening}"))]));

    let mut template = fs::read_to_string("web/index.html")?;
    for (mark, value) in [("{{base}}", BASE), ("{{origin}}", ORIGIN), ("{{css}}", &css), ("{{js}}", &js), ("{{wasm}}", &wasm), ("{{files}}", &serde_json::to_string(&files)?)] {
        if !template.contains(mark) {
            return Err(format!("index.html does not use {mark}").into());
        }
        template = template.replace(mark, value);
    }
    let all = pages::all(&leagues);
    let write = |page: &pages::Page| -> std::io::Result<()> {
        let preload = files.get(&page.league).and_then(|f| f.get("season")).map(|f| format!("<link rel=\"preload\" href=\"{f}\" as=\"fetch\" crossorigin>\n")).unwrap_or_default();
        let html = template.replace("{{lang}}", LANGUAGES[page.lang]).replace("{{head}}", &format!("{}{preload}", page.head())).replace("{{text}}", &page.text);
        let file = dist.join(page.file());
        fs::create_dir_all(file.parent().unwrap_or(dist))?;
        fs::write(file, html)
    };
    // Thousands of small files; one after the other takes minutes on Windows.
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    std::thread::scope(|s| {
        let parts: Vec<_> = all.chunks(all.len().div_ceil(threads)).map(|part| s.spawn(|| part.iter().try_for_each(write))).collect();
        parts.into_iter().try_for_each(|p| p.join().expect("a thread that writes pages"))
    })?;
    fs::write(dist.join("sitemap.xml"), pages::sitemap(&all))?;
    fs::write(dist.join("robots.txt"), format!("User-agent: *\nAllow: /\nSitemap: {ORIGIN}{BASE}sitemap.xml\n"))?;
    println!("{:>8} pages", all.len());
    for entry in fs::read_dir(dist)? {
        let entry = entry?;
        if entry.file_type()?.is_file() {
            println!("{:>8} {}", entry.metadata()?.len(), entry.file_name().display());
        }
    }
    Ok(())
}

fn serve() -> Result<()> {
    let listener = TcpListener::bind("127.0.0.1:5190")?;
    println!("http://localhost:5190{BASE}");
    for stream in listener.incoming() {
        let mut stream = stream?;
        std::thread::spawn(move || {
            let mut buffer = [0; 8192];
            let n = stream.read(&mut buffer).unwrap_or(0);
            let request = String::from_utf8_lossy(&buffer[..n]);
            let asked = request.split(' ').nth(1).unwrap_or("/").split('?').next().unwrap_or("/");
            // Like GitHub Pages: folders end with a slash, and an unknown address gets 404.html.
            let known = |path: &str| !path.split(['/', '\\']).any(|p| p == "..") && !path.contains(':');
            let path = asked.strip_prefix(BASE).filter(|p| known(p));
            let folder = |p: &str| p.is_empty() || p.ends_with('/');
            let moved = match path {
                None if asked == "/" => Some(BASE.to_string()),
                Some(p) if !folder(p) && Path::new("dist").join(p).is_dir() => Some(format!("{asked}/")),
                _ => None,
            };
            if let Some(to) = moved {
                let _ = stream.write_all(format!("HTTP/1.1 302 Found\r\nLocation: {to}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").as_bytes());
                return;
            }
            let path = path.map(|p| if folder(p) { format!("{p}index.html") } else { p.to_string() }).unwrap_or_default();
            let body = (!path.is_empty()).then(|| fs::read(Path::new("dist").join(&path)).ok()).flatten();
            let kind = match path.rsplit('.').next() {
                Some("html") => "text/html; charset=utf-8", Some("js") => "text/javascript", Some("css") => "text/css", Some("wasm") => "application/wasm",
                Some("json") => "application/json", Some("svg") => "image/svg+xml", Some("png") => "image/png", Some("jpg") => "image/jpeg", Some("woff2") => "font/woff2", Some("mp4") => "video/mp4", _ => "application/octet-stream",
            };
            let kind = if body.is_none() { "text/html; charset=utf-8" } else { kind };
            // Browsers ask for parts of a video to be able to jump in it.
            let from = request.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("range: bytes=")?.split('-').next()?.parse::<usize>().ok());
            let (status, extra, body) = match (body, from) {
                (None, _) => ("404 Not Found", String::new(), fs::read("dist/404.html").unwrap_or_default()),
                (Some(b), Some(n)) if n < b.len() => ("206 Partial Content", format!("Content-Range: bytes {n}-{}/{}\r\n", b.len() - 1, b.len()), b[n..].to_vec()),
                (Some(b), _) => ("200 OK", "Accept-Ranges: bytes\r\n".into(), b),
            };
            let head = format!("HTTP/1.1 {status}\r\n{extra}Content-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n", body.len());
            // The browser may have gone away; nothing to do about it.
            let _ = stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(&body));
        });
    }
    Ok(())
}

fn main() -> Result<()> {
    match std::env::args().nth(1).as_deref() {
        Some("build") => build(std::env::args().any(|a| a == "quick")),
        Some("serve") => serve(),
        _ => Err("use `build`, `build quick` or `serve`".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The front page must say the same as the pages of each league.
    #[test]
    fn the_front_page_equals_the_forecasts() {
        std::env::set_current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
        for rules in LEAGUES {
            let (site, _) = site_data(rules).unwrap();
            let slugs = Slugs::new(&site);
            let shown = glance(&site, &slugs).unwrap();
            let teams = &site.forecast.current.teams;
            assert_eq!(shown.draws, site.forecast.draws);
            assert_eq!(shown.titles.len(), teams.values().filter(|t| t.title >= 0.005).count(), "{}", rules.id);
            assert!(shown.titles.iter().all(|(id, chance)| teams[id].title == *chance));
            assert!(shown.titles.is_sorted_by(|a, b| a.1 >= b.1));
            let sum: f64 = shown.titles.iter().map(|t| t.1).sum();
            assert!(sum > 0.9 && sum < 1.0001, "{}: {sum}", rules.id);
            let mut places: Vec<_> = shown.clubs.iter().map(|c| c.value as usize).collect();
            places.sort_unstable();
            assert!(places.into_iter().eq(1..=rules.clubs), "{}", rules.id);
        }
    }
}
