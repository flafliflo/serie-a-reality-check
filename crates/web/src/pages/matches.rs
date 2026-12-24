//! Coming games, marks for the played ones and a front page made of our own numbers.
use crate::buzz::{best_games, front_page, highlight, hype, reason};
use crate::data::{fc, fixture, latest, name, next_round, rules, site};
use crate::fmt::{day, matchday, num, percent};
use crate::i18n::{code, lang, pick};
use crate::parts::{Choice, Crest};
use crate::router::href;
use crate::showdown::Showdown;
use crate::t;
use leptos::prelude::*;
use model::site::SiteMatch;

/// The chances of a game as a bar and as numbers.
pub fn split([home, draw, away]: [f64; 3]) -> impl IntoView {
    let part = |class: &'static str, p: f64| view! { <i class=class style=format!("flex-grow:{p}")></i> };
    view! {
        <span class="split" aria-hidden="true">{part("s-home", home)}{part("s-draw", draw)}{part("s-away", away)}</span>
        <span class="split-text"><span>{percent(home)}</span><span>{percent(draw)}</span><span>{percent(away)}</span></span>
    }
}

/// One line in a list of games.
#[allow(clippy::too_many_arguments)]
pub fn game_row(i: usize, url: String, date: &str, home: &str, away: &str, score: Option<(u8, u8)>, chance: Option<[f64; 3]>, hype: Option<f64>, call: Option<bool>) -> impl IntoView + use<> {
    let middle = match (score, chance) {
        (Some((x, y)), _) => view! { <b>{format!("{x} – {y}")}</b> }.into_any(),
        (None, Some(p)) => split(p).into_any(),
        _ => "–".into_any(),
    };
    view! {
        <li style=format!("--i:{i}")><a href=url>
            <span class="date">{day(date)}</span>
            <span class="home">{name(home)}<Crest id=home.to_string()/></span>
            <span class="mid">{middle}</span>
            <span class="away"><Crest id=away.to_string()/>{name(away)}</span>
            <span class="hype">{hype.map(|h| view! { <b>{num(h, 1)}</b><small>{pick("Anticipation", "Vorfreude", "Attesa")}</small> })}{call.map(|right| view! { <b class="call" class:right=right>{if right { "\u{2713}" } else { "\u{2715}" }}</b><small>{if right { pick("Right", "Richtig", "Giusta") } else { pick("Wrong", "Falsch", "Sbagliata") }}</small> })}</span>
        </a></li>
    }
}

/// Whether the result the model held most likely before the game came true.
fn right(m: &SiteMatch) -> Option<bool> {
    let ((x, y), p) = (m.score?, m.before?);
    let came = match x.cmp(&y) { std::cmp::Ordering::Greater => 0, std::cmp::Ordering::Equal => 1, std::cmp::Ordering::Less => 2 };
    Some(p.iter().all(|q| *q <= p[came]))
}

/// Right calls and games with a call.
pub fn calls(games: impl Iterator<Item = &'static SiteMatch>) -> (usize, usize) {
    games.filter_map(right).fold((0, 0), |(hits, n), r| (hits + usize::from(r), n + 1))
}

#[component]
fn Round(k: usize) -> impl IntoView {
    let mut games: Vec<&'static SiteMatch> = site().matches.iter().filter(|m| m.matchday == k).collect();
    games.sort_by_key(|m| (&m.date, &m.id));
    let ((hits, n), (all, of)) = (calls(games.iter().copied()), calls(site().matches.iter()));
    let rows = games.into_iter().enumerate().map(|(i, m)| {
        let chance = fixture(&m.id).map(|f| [f.p_home, f.p_draw, f.p_away]);
        game_row(i, href("match", &m.id), &m.date, &m.home, &m.away, m.score, chance, m.score.is_none().then(|| hype(m)), right(m))
    }).collect_view();
    view! {
        {(n > 0).then(|| view! { <p class="calls"><strong>{t!("{hits} of {n} right.", "{hits} von {n} richtig.", "{hits} su {n} giuste.")}</strong>" "{t!("The result we held most likely, season so far: {all} of {of}.", "Gezählt wird der wahrscheinlichste Ausgang, bisher in der Saison: {all} von {of}.", "Conta l\u{2019}esito più probabile, finora in stagione: {all} su {of}.")}</p> })}
        <ol class="fixtures">{rows}</ol>
    }
}

fn papers() -> &'static [(&'static str, &'static str)] {
    match rules().id {
        "serie-a" => &[("La Gazzetta dello Sport", "https://www.gazzetta.it/Calcio/Serie-A/"), ("Tuttosport", "https://www.tuttosport.com/"), ("Corriere dello Sport", "https://www.corrieredellosport.it/")],
        "premier-league" => &[("BBC Sport", "https://www.bbc.com/sport/football/premier-league"), ("The Guardian", "https://www.theguardian.com/football/premierleague"), ("Sky Sports", "https://www.skysports.com/premier-league")],
        _ => &[("kicker", "https://www.kicker.de/bundesliga/startseite"), ("Sportschau", "https://www.sportschau.de/fussball/bundesliga")],
    }
}

#[component]
pub fn Matches() -> impl IntoView {
    let next = next_round();
    let top = highlight(&next);
    let mut rounds: Vec<usize> = site().matches.iter().map(|m| m.matchday).collect();
    rounds.sort_unstable();
    rounds.dedup();
    let first = next.first().map_or(latest(), |m| m.matchday);
    let at = RwSignal::new(first);
    let lowest = rounds.first().copied().unwrap_or(first);
    let last = rounds.last().copied().unwrap_or(first);
    let step = move |by: isize| {
        let i = rounds.iter().position(|k| *k == at.get_untracked()).unwrap_or(0) as isize + by;
        if let Some(k) = usize::try_from(i).ok().and_then(|i| rounds.get(i)) {
            at.set(*k);
        }
    };
    let (back, on) = (step.clone(), step);
    let span = RwSignal::new("round");
    let stories = front_page();
    let printed = { let d = day(&site().updated); let y = site().updated.get(..4).unwrap_or("").to_string(); format!("{d} {y}") };
    view! {
        {match top {
            Some(m) => view! { <Showdown id=&m.id/> }.into_any(),
            None => view! { <header class="wrap opening"><h1 tabindex="-1">{pick("The season is over.", "Die Saison ist vorbei.", "La stagione è finita.")}</h1></header> }.into_any(),
        }}
            <section class="band"><div class="wrap">
                <div class="head"><h2>{move || matchday(at.get())}</h2><div class="steps">
                    <button type="button" class="round-button" aria-label=pick("Previous matchday", "Voriger Spieltag", "Giornata precedente") disabled=move || at.get() <= lowest on:click=move |_| back(-1)><i class="to-left"></i></button>
                    <button type="button" class="round-button" aria-label=pick("Next matchday", "Nächster Spieltag", "Giornata successiva") disabled=move || at.get() == last on:click=move |_| on(1)><i></i></button>
                </div></div>
                {move || view! { <Round k=at.get()/> }}
            </div></section>
        <section class="band dark ratings"><div class="wrap">
            <div class="head"><h2>{pick("How good was it?", "Wie gut war das Spiel?", "Quanto è stata bella?")}</h2>
                <Choice label=pick("Games", "Spiele", "Partite") options=vec![("round", pick("Last matchday", "Letzter Spieltag", "Ultima giornata")), ("season", pick("Whole season", "Ganze Saison", "Tutta la stagione"))] value=span on_pick=move |v| span.set(v)/></div>
            {move || {
                let list = if span.get() == "round" { best_games(Some(latest())) } else { best_games(None) };
                view! { <ol class="marks-list">{list.into_iter().take(6).enumerate().map(|(i, r)| {
                    let (x, y) = r.game.score.unwrap_or_default();
                    view! { <li style=format!("--i:{i};--v:{:.3}", r.score / 10.)>
                        <a href=href("match", &r.game.id)><span class="mark"><b>{num(r.score, 1)}</b></span>
                        <span class="pair"><strong><Crest id=r.game.home.clone()/>{name(&r.game.home)}" "{format!("{x}:{y}")}" "{name(&r.game.away)}<Crest id=r.game.away.clone()/></strong>
                        <small>{if r.reasons.is_empty() { day(&r.game.date) } else { r.reasons.iter().map(reason).collect::<Vec<_>>().join(", ") }}</small></span></a>
                    </li> }
                }).collect_view()}</ol> }
            }}
            <p class="fine">{pick("Our mark from 1 to 10 counts goals, late deciders, comebacks, surprises and the strength of both clubs. It does not judge how anyone played.", "Unsere Note von 1 bis 10 zählt Tore, späte Entscheidungen, Wenden, Überraschungen und die Stärke beider Klubs. Wie jemand gespielt hat, bewertet sie nicht.", "Il nostro voto da 1 a 10 considera gol, reti decisive nel finale, rimonte, sorprese e la forza dei due club. Non giudica il gioco.")}</p>
        </div></section>
        <section class="band press"><div class="wrap">
            <article class="paper" lang=code(lang())>
                <header><span>{matchday(fc().matchday)}</span><h2>"Calciometro"</h2><span>{printed}</span></header>
                {stories.into_iter().map(|s| view! { <a class="story" href=s.link><h3>{s.title}</h3><p>{s.text}</p></a> }).collect_view()}
                <footer>{pick("Headlines written by our model from the numbers, not by a newspaper.", "Diese Schlagzeilen schreibt unser Modell aus den Zahlen, keine Zeitung.", "Titoli scritti dal nostro modello in base ai numeri, non da un giornale.")}</footer>
            </article>
            <p class="papers"><span>{pick("Read the real papers:", "Zu den echten Zeitungen:", "I giornali veri:")}</span>
                {papers().iter().map(|(name, url)| view! { <a class="link" href=*url target="_blank" rel="noopener">{*name}</a>" " }).collect_view()}</p>
        </div></section>
    }
}
