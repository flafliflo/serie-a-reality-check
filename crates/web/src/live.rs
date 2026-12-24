//! Scores of the games that are on now, and the statistics of a game. A job on GitHub renews the file on match days.
use crate::data::{game, name, site};
use crate::fmt::{num, percent};
use crate::i18n::pick;
use crate::parts::Crest;
use crate::router::href;
use crate::t;
use js_sys::Date;
use leptos::prelude::*;
use model::live::{Figures, Live, LiveGame, Phase};
use std::collections::HashMap;
use model::site::SiteMatch;
use std::sync::OnceLock;
use std::time::Duration;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

const EVERY: Duration = Duration::from_secs(120);
const MINUTE: f64 = 60_000.;

static LIVE: OnceLock<ArcRwSignal<Option<Live>>> = OnceLock::new();

fn live() -> &'static ArcRwSignal<Option<Live>> {
    LIVE.get_or_init(|| ArcRwSignal::new(None))
}

fn today() -> String {
    String::from(Date::new_0().to_iso_string()).chars().take(10).collect()
}

/// The live state of a game of today. None once the final result is part of the site.
pub fn state(m: &'static SiteMatch) -> Option<LiveGame> {
    live().get()?.games.into_iter().find(|g| g.id == m.id && m.score.is_none())
}

async fn load() -> Result<Live, JsValue> {
    let url = js_sys::Reflect::get(&window(), &"live".into())?.as_string().ok_or("no address")?;
    let options = web_sys::RequestInit::new();
    options.set_headers(&js_sys::JSON::parse(r#"{"Accept":"application/vnd.github.raw"}"#)?);
    let response: web_sys::Response = JsFuture::from(window().fetch_with_str_and_init(&url, &options)).await?.dyn_into()?;
    if !response.ok() {
        return Err(response.status().into());
    }
    let text = JsFuture::from(response.text()?).await?.as_string().ok_or("no text")?;
    serde_json::from_str(&text).map_err(|e| e.to_string().into())
}

/// Whether a game of today may have news: it starts soon or is not over yet.
fn worth_asking() -> bool {
    let now = Date::now();
    let known = live().get_untracked();
    // Sources sometimes disagree by a day about a game that was moved.
    let near = |m: &&SiteMatch| (now - Date::parse(&format!("{}T12:00:00Z", m.date))).abs() < 36. * 60. * MINUTE;
    site().matches.iter().filter(|m| m.score.is_none()).filter(near).any(|m| {
        let soon = m.kickoff.as_deref().is_none_or(|k| now > Date::parse(k) - 10. * MINUTE);
        soon && !known.iter().flat_map(|l| &l.games).any(|g| g.id == m.id && g.phase.done())
    })
}

fn refresh() {
    if document().hidden() || !worth_asking() {
        return;
    }
    wasm_bindgen_futures::spawn_local(async {
        // Without the file, or without a connection, the page simply shows no live scores.
        if let Ok(fresh) = load().await
            && fresh.at.get(..10) == Some(today().as_str())
            && live().get_untracked().as_ref() != Some(&fresh)
        {
            live().set(Some(fresh));
        }
    });
}

/// Starts looking for live scores. Does nothing on days without games.
pub fn start() {
    refresh();
    set_interval(refresh, EVERY);
    let back = window_event_listener_untyped("visibilitychange", |_| refresh());
    // It listens as long as the page is open.
    std::mem::forget(back);
}

/// Time of day where the visitor is.
pub fn clock(iso: &str) -> String {
    let d = Date::new(&iso.into());
    format!("{:02}:{:02}", d.get_hours(), d.get_minutes())
}

pub fn status(g: &LiveGame) -> String {
    match (g.phase, g.minute) {
        (Phase::Before, _) => clock(&g.kickoff),
        (Phase::First | Phase::Second, Some(n)) => format!("{n}\u{2032}"),
        (Phase::First | Phase::Second, None) => "Live".into(),
        (Phase::Break, _) => pick("Half time", "Pause", "Intervallo").into(),
        (Phase::Over, _) => pick("Full time", "Ende", "Finale").into(),
        (Phase::Off, _) => pick("Not played", "Verschoben", "Rinviata").into(),
    }
}

/// When the scores were read. They come every few minutes, never by the second.
fn stamp(l: &Live) -> String {
    let time = clock(&l.at);
    let old = Date::now() - Date::parse(&l.at) > 35. * MINUTE && l.games.iter().any(|g| g.phase.playing());
    if old {
        t!("Last update {time}. No new scores right now.", "Stand {time}. Im Moment kommen keine neuen Daten.", "Aggiornato alle {time}. Al momento nessun nuovo dato.")
    } else {
        t!("As of {time}", "Stand {time}", "Aggiornato alle {time}")
    }
}

/// The strip under the menu while games are on.
#[component]
pub fn LiveBar() -> impl IntoView {
    move || {
        let l = live().get()?;
        let games: Vec<(LiveGame, &'static SiteMatch)> = l.games.iter().filter_map(|g| Some((g.clone(), game(&g.id)?))).collect();
        if games.is_empty() || !games.iter().any(|(g, _)| g.phase.playing() || g.phase == Phase::Before) {
            return None;
        }
        let on = games.iter().any(|(g, _)| g.phase.playing());
        let stamp = stamp(&l);
        Some(view! {
            <section class="live-bar" aria-label=pick("Games today", "Spiele heute", "Partite di oggi")><div class="wrap">
                <p class:live-on=on><b>{if on { "Live" } else { pick("Today", "Heute", "Oggi") }}</b><small>{stamp}</small></p>
                <ul>{games.into_iter().map(|(g, m)| {
                    let score = g.score.filter(|_| g.phase != Phase::Before).map_or("\u{2013}".into(), |(x, y)| format!("{x}\u{2009}\u{2013}\u{2009}{y}"));
                    view! { <li><a href=href("match", &g.id) class:live-on=g.phase.playing()>
                        <Crest id=m.home.clone()/><span class="sr">{name(&m.home)}</span><b>{score}</b><span class="sr">{name(&m.away)}</span><Crest id=m.away.clone()/><small>{status(&g)}</small>
                    </a></li> }
                }).collect_view()}</ul>
            </div></section>
        })
    }
}

fn label(key: &str) -> &'static str {
    match key {
        "possession" => pick("Possession", "Ballbesitz", "Possesso palla"),
        "xg" => pick("Expected goals (xG)", "Erwartete Tore (xG)", "Gol attesi (xG)"),
        "shots" => pick("Shots", "Schüsse", "Tiri"),
        "onTarget" => pick("Shots on target", "Schüsse aufs Tor", "Tiri in porta"),
        "chances" => pick("Big chances", "Grosschancen", "Grandi occasioni"),
        "passes" => pick("Passes completed", "Angekommene Pässe", "Passaggi riusciti"),
        "corners" => pick("Corners", "Ecken", "Angoli"),
        "fouls" => pick("Fouls", "Fouls", "Falli"),
        "offsides" => pick("Offsides", "Abseits", "Fuorigioco"),
        "saves" => pick("Saves", "Paraden", "Parate"),
        "yellow" => pick("Yellow cards", "Gelbe Karten", "Ammonizioni"),
        _ => pick("Red cards", "Rote Karten", "Espulsioni"),
    }
}

fn shown(key: &str, value: f64, digits: usize) -> String {
    match key {
        "possession" | "passes" => percent(value),
        "xg" => num(value, 2),
        _ => num(value, digits),
    }
}

/// Both sides of every figure, home on the left.
#[component]
pub fn Duels(figures: Figures) -> impl IntoView {
    let order = ["possession", "xg", "shots", "onTarget", "chances", "passes", "corners", "fouls", "offsides", "saves", "yellow", "red"];
    view! {
        <dl class="figures">{order.into_iter().filter_map(|k| Some((k, *figures.get(k)?))).map(|(k, (x, y))| view! {
            <div><dt>{label(k)}</dt><dd class:lead-side={x > y}>{shown(k, x, 0)}</dd><dd class:lead-side={y > x}>{shown(k, y, 0)}</dd>
                {(x + y > 0.).then(|| view! { <span class="split" aria-hidden="true"><i style=format!("flex-grow:{x}")></i><i class="s-away" style=format!("flex-grow:{y}")></i></span> })}
            </div>
        }).collect_view()}</dl>
    }
}

/// Score and statistics while the final result is not in yet.
#[component]
pub fn LiveNow(m: &'static SiteMatch) -> impl IntoView {
    move || state(m).filter(|g| g.phase.playing() || g.phase == Phase::Over).map(|g| {
        let (x, y) = g.score.unwrap_or_default();
        let figures = g.figures.clone();
        view! { <section class="wrap opening live-now"><div class="narrow">
            <p class:live-on=g.phase.playing()><b>{status(&g)}</b><small>{live().get().map(|l| stamp(&l))}</small></p>
            <p class="live-score"><Crest id=m.home.clone() large=true/><span class="sr">{name(&m.home)}</span><b>{format!("{x} \u{2013} {y}")}</b><span class="sr">{name(&m.away)}</span><Crest id=m.away.clone() large=true/></p>
            {if figures.is_empty() {
                view! { <p class="fine center">{pick("Statistics follow during the first half.", "Statistiken folgen im Lauf der ersten Halbzeit.", "Le statistiche arrivano durante il primo tempo.")}</p> }.into_any()
            } else {
                view! { <Duels figures/><p class="fine center">{pick("Statistics are read about four times per game.", "Die Statistiken werden rund viermal pro Spiel gelesen.", "Le statistiche vengono lette circa quattro volte a partita.")}</p> }.into_any()
            }}
        </div></section> }
    })
}

struct Average {
    key: &'static str,
    value: f64,
    /// Place among the clubs, when every club has enough games.
    rank: Option<usize>,
}

/// Averages of a club over the games that have statistics, and how many those are.
fn averages(matches: &[SiteMatch], clubs: &[&str], id: &str) -> (usize, Vec<Average>) {
    // Number and sum for each club and figure, its own and what opponents reached.
    let mut sums = HashMap::<(&str, &str, bool), (usize, f64)>::new();
    for m in matches {
        for (key, &(x, y)) in &m.figures {
            for (club, own, other) in [(&m.home, x, y), (&m.away, y, x)] {
                for (against, value) in [(false, own), (true, other)] {
                    let sum = sums.entry((club, key, against)).or_default();
                    *sum = (sum.0 + 1, sum.1 + value);
                }
            }
        }
    }
    let mean = |club: &str, key: &str, against: bool| {
        let (n, sum) = sums.get(&(club, key, against)).copied().unwrap_or_default();
        (n, sum / n.max(1) as f64)
    };
    let games = mean(id, "shots", false).0;
    // Key, figure, of the opponent, and whether less is better.
    let list = [("xg", "xg", false), ("xgAgainst", "xg", true), ("shots", "shots", false), ("onTarget", "onTarget", false), ("possession", "possession", false), ("passes", "passes", false)];
    let rows = list.into_iter().filter_map(|(key, figure, against)| {
        let (n, value) = mean(id, figure, against);
        let all: Vec<(usize, f64)> = clubs.iter().map(|c| mean(c, figure, against)).collect();
        let better = |v: f64| if against { v < value - 1e-9 } else { v > value + 1e-9 };
        let rank = all.iter().all(|a| a.0 >= 5).then(|| 1 + all.iter().filter(|a| better(a.1)).count());
        (n >= 3).then_some(Average { key, value, rank })
    }).collect();
    (games, rows)
}

/// How a club plays, in numbers per game.
#[component]
pub fn ClubFigures(id: &'static str) -> impl IntoView {
    let clubs: Vec<&str> = crate::data::ids().collect();
    let all = clubs.len();
    let (n, rows) = averages(&site().matches, &clubs, id);
    (!rows.is_empty()).then(|| view! {
        <h2>{pick("Per game", "Pro Spiel", "A partita")}</h2>
        <dl class="per-game">{rows.into_iter().map(|a| {
            let (key, text) = match a.key { "xgAgainst" => ("xg", pick("xG allowed", "xG zugelassen", "xG concessi")), k => (k, label(k)) };
            view! { <div><dt>{text}</dt><dd>{shown(key, a.value, 1)}</dd>{a.rank.map(|r| { let r = crate::fmt::ordinal(r); view! { <dd class="rank">{t!("{r} of {all}", "{r} von {all}", "{r} su {all}")}</dd> } })}</div> }
        }).collect_view()}</dl>
        <p class="fine">{t!("Average of the last {n} league games. xG: goals to expect from the chances.", "Schnitt aus den letzten {n} Ligaspielen. xG: Tore, die man aus den Chancen erwarten kann.", "Media delle ultime {n} partite di campionato. xG: gol attesi dalle occasioni create.")}</p>
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn averages_know_home_and_away() {
        let game = |home: &str, away: &str, x: f64, y: f64| SiteMatch { before: None,
            id: format!("{home}-{away}"), matchday: 1, date: String::new(), kickoff: None, home: home.into(), away: away.into(), score: None, video: None, watch: None, goals: vec![],
            figures: [("xg".to_string(), (x, y)), ("shots".to_string(), (x, y))].into(),
        };
        let list: Vec<SiteMatch> = (0..5).flat_map(|_| [game("A", "B", 2., 1.), game("B", "A", 0., 3.)]).collect();
        let (n, rows) = averages(&list, &["A", "B"], "A");
        let find = |k: &str| rows.iter().find(|r| r.key == k).map(|r| (r.value, r.rank));
        assert_eq!(n, 10);
        assert_eq!(find("xg"), Some((2.5, Some(1))));
        assert_eq!(find("xgAgainst"), Some((0.5, Some(1))));
        assert_eq!(find("possession"), None);
        // A club without enough games takes the places away, not the averages.
        assert_eq!(averages(&list, &["A", "B", "C"], "A").1[0].rank, None);
    }
}
