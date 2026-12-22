//! Builds the website into `dist/` and serves it for a local look.
//!   cargo run -p xtask -- build     data, WebAssembly and static files
//!   cargo run -p xtask -- serve     http://localhost:5190
use model::{site::*, types::*};
use serde::de::DeserializeOwned;
use std::{fs, io::{Read, Write}, net::TcpListener, path::{Path, PathBuf}, process::Command};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn read<T: DeserializeOwned>(name: &str) -> Result<T> {
    let path = format!("data/serie-a/{name}.json");
    let bytes = fs::read(&path).map_err(|e| format!("{path}: {e}"))?;
    Ok(serde_json::from_slice(&bytes).map_err(|e| format!("{path}: {e}"))?)
}

fn read_videos(path: &Path) -> Result<Map<String>> {
    #[derive(serde::Deserialize)]
    struct Videos { videos: Map<String> }
    let videos = match fs::read(path) {
        Ok(bytes) => serde_json::from_slice::<Videos>(&bytes)?.videos,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Map::new(),
        Err(e) => return Err(e.into()),
    };
    for (game, id) in &videos {
        if id.len() != 11 || !id.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-')) {
            return Err(format!("invalid YouTube id for {game}").into());
        }
    }
    Ok(videos)
}

/// Where the goals are in the videos: game, then minute with h (home) or a (away), then first and last second.
fn read_clips(path: &Path) -> Result<Map<Map<(u16, u16)>>> {
    let clips: Map<Map<(u16, u16)>> = if path.exists() { serde_json::from_slice(&fs::read(path)?)? } else { Map::new() };
    match clips.iter().find(|(_, goals)| goals.values().any(|(a, b)| a >= b)) {
        Some((game, _)) => Err(format!("a clip of {game} ends before it starts").into()),
        None => Ok(clips),
    }
}

fn site_data() -> Result<(Site, Map<Career>)> {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Stamp {
        generated_at: String,
    }
    let (season, Players { players, .. }, extras): (Season, Players, Extras) = (read("season")?, read("players")?, read("extras")?);
    let Projections { players: mut projections, mut head_to_head, .. } = read("projections")?;
    let rules = &model::rules::SERIE_A;
    if season.teams.len() != rules.clubs || season.matches.len() != rules.matches() {
        return Err("the season data is incomplete".into());
    }
    // Written by `update -- stats`. The site works without it.
    let mut extra: model::live::Statistics = if Path::new("data/serie-a/statistics.json").exists() { read("statistics")? } else { Default::default() };
    let clips = read_clips(Path::new("data/serie-a/clips.json"))?;
    let mut videos = read_videos(Path::new("data/serie-a/videos.json"))?;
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
        SiteMatch { video: videos.remove(&m.id), figures: extra.games.remove(&m.id).unwrap_or_default(), kickoff, id: m.id, matchday: m.matchday, date: m.date, home: m.home, away: m.away, score, goals }
    }).collect();
    let players = players.into_iter().map(|p| {
        let projection = projections.remove(&p.id).ok_or_else(|| format!("no projection for {}", p.id))?;
        let against = head_to_head.remove(&p.id).unwrap_or_default();
        Ok(SitePlayer { name: p.name, team: p.team_id, position: p.position, left: p.left_club, apps: p.apps, goals: p.goals, conceded: p.conceded, yellow: p.yellow, last: p.last_season, projection, against, id: p.id })
    }).collect::<Result<_>>()?;
    let clubs: std::collections::BTreeSet<String> = season.teams.iter().map(|t| t.id.clone()).collect();
    let past = read::<History>("history")?.seasons.into_iter().filter(|s| s.competition == rules.name && s.season != season.season).flat_map(|s| s.results)
        .filter(|r| clubs.contains(&r.2) && clubs.contains(&r.3)).map(|(date, _, home, away, x, y)| (date, home, away, x, y)).collect();
    let site = Site {
        competition: rules.id.into(),
        season: season.season,
        updated: read::<Stamp>("season")?.generated_at,
        teams: season.teams,
        matches,
        players,
        forecast: read("forecast")?,
        transfers: extras.transfers.into_iter().filter(|t| t.kind != TransferKind::LoanEnd).collect(),
        backtest: read("backtest")?,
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
    let mut html = fs::read_to_string("web/index.html")?;
    let mut put = |mark: &str, name: &str, ext: &str, bytes: &[u8]| -> Result<()> {
        let file = format!("{name}-{}.{ext}", hash(bytes));
        fs::write(dist.join(&file), bytes)?;
        if !html.contains(mark) {
            return Err(format!("index.html does not use {mark}").into());
        }
        html = html.replace(mark, &file);
        Ok(())
    };
    let mut bindings = wasm_bindgen_cli_support::Bindgen::new();
    let mut output = bindings.input_path(target.join("wasm32-unknown-unknown").join(profile).join("web.wasm")).web(true)?.typescript(false).generate_output()?;
    put("{{wasm}}", "app", "wasm", &output.wasm_mut().emit_wasm())?;
    put("{{js}}", "app", "js", output.js().as_bytes())?;
    let (site, careers) = site_data()?;
    put("{{data}}", "season", "json", &serde_json::to_vec(&site)?)?;
    put("{{careers}}", "careers", "json", &serde_json::to_vec(&careers)?)?;
    put("{{css}}", "style", "css", &fs::read("web/style.css")?)?;
    fs::remove_file(dist.join("style.css"))?;
    fs::write(dist.join("index.html"), html)?;
    for entry in fs::read_dir(dist)? {
        let entry = entry?;
        println!("{:>8} {}", entry.metadata()?.len(), entry.file_name().display());
    }
    Ok(())
}

fn serve() -> Result<()> {
    let listener = TcpListener::bind("127.0.0.1:5190")?;
    println!("http://localhost:5190");
    for stream in listener.incoming() {
        let mut stream = stream?;
        std::thread::spawn(move || {
            let mut buffer = [0; 8192];
            let n = stream.read(&mut buffer).unwrap_or(0);
            let request = String::from_utf8_lossy(&buffer[..n]);
            let path = request.split(' ').nth(1).unwrap_or("/").split('?').next().unwrap_or("/").trim_start_matches('/').to_string();
            let path = if path.is_empty() { "index.html".into() } else { path };
            let safe = !path.split(['/', '\\']).any(|p| p == "..") && !path.contains(':');
            let body = safe.then(|| fs::read(Path::new("dist").join(&path)).ok()).flatten();
            let kind = match path.rsplit('.').next() {
                Some("html") => "text/html; charset=utf-8", Some("js") => "text/javascript", Some("css") => "text/css", Some("wasm") => "application/wasm",
                Some("json") => "application/json", Some("svg") => "image/svg+xml", Some("png") => "image/png", Some("jpg") => "image/jpeg", Some("woff2") => "font/woff2", Some("mp4") => "video/mp4", _ => "application/octet-stream",
            };
            // Browsers ask for parts of a video to be able to jump in it.
            let from = request.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("range: bytes=")?.split('-').next()?.parse::<usize>().ok());
            let (status, extra, body) = match (body, from) {
                (None, _) => ("404 Not Found", String::new(), b"Not found".to_vec()),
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
