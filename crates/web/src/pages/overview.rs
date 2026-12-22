//! All competitions at a glance.
use crate::data::glances;
use crate::fmt::{day, num, percent, signed};
use crate::hero::{Hero, Table};
use crate::i18n::{lang, pick};
use crate::parts::Crest;
use crate::router::{at, leagues};
use crate::t;
use leptos::prelude::*;
use model::site::{Glance, NextGame, Place};

fn club(p: &'static Place) -> &'static str {
    model::text::club(&p.id, &p.name, lang() as usize)
}

fn league(g: &Glance) -> &'static str {
    model::rules::by_id(&g.league).map_or("", |r| r.name)
}

#[component]
fn NextUp(g: &'static Glance, n: &'static NextGame) -> impl IntoView {
    let part = |class: &'static str, p: f64| view! { <i class=class style=format!("flex-grow:{p}")></i> };
    view! {
        <a class="outlook tile" href=at(&g.league, "match", &n.slug)>
            <small>{pick("Next big game", "Nächstes grosses Spiel", "La prossima grande partita")}", "{day(&n.date)}</small>
            <span class="sides"><span><Crest id=n.home.id.clone()/>{club(&n.home)}</span><span><Crest id=n.away.id.clone()/>{club(&n.away)}</span></span>
            <span class="split" aria-hidden="true">{part("s-home", n.home.value)}{part("s-draw", n.draw)}{part("s-away", n.away.value)}</span>
            <span class="split-text"><span>{percent(n.home.value)}</span><span>{pick("Draw", "Remis", "Pari")}" "{percent(n.draw)}</span><span>{percent(n.away.value)}</span></span>
        </a>
    }
}

#[component]
fn League(g: &'static Glance) -> impl IntoView {
    let fact = |label: &'static str, p: &'static Place, value: String| view! {
        <li><a href=at(&g.league, "team", &p.slug)><small>{label}</small><Crest id=p.id.clone()/><strong>{club(p)}</strong><span>{value}</span></a></li>
    };
    let (points, extra, chance) = (num(g.leader.value, 0), signed(g.surprise.value, 0), percent(g.favourite.value));
    let k = g.matchday;
    view! {
        <section class="band glance"><div class="wrap">
            <div class="head"><h2><a href=at(&g.league, "home", "")>{league(g)}</a></h2><p>{t!("After {k} matchdays", "Nach {k} Spieltagen", "Dopo {k} giornate")}</p></div>
            <ul>
                {fact(pick("In the lead", "An der Spitze", "In testa"), &g.leader, t!("{points} points", "{points} Punkte", "{points} punti"))}
                {fact(pick("Title favourite", "Titelfavorit", "Favorita per il titolo"), &g.favourite, t!("{chance} chance", "{chance} Chance", "{chance} di probabilità"))}
                {fact(pick("Biggest surprise", "Grösste Überraschung", "La sorpresa"), &g.surprise, t!("{extra} points against the prediction", "{extra} Punkte zur Prognose", "{extra} punti sulla previsione"))}
            </ul>
            {g.next.as_ref().map(|n| view! { <NextUp g=g n=n/> })}
            <p class="center"><a class="more" href=at(&g.league, "home", "")>{let name = league(g); t!("Everything about the {name}", "Alles zur {name}", "Tutto sulla {name}")}</a></p>
        </div></section>
    }
}

#[component]
pub fn Overview() -> impl IntoView {
    let tables = glances().iter().map(|g| Table { league: league(g), clubs: g.clubs.iter().enumerate().map(|(then, p)| (p.id.as_str(), then, p.value as usize - 1)).collect() }).collect();
    view! {
        <Hero tables=tables what=pick("This site forecasts Europe\u{2019}s big leagues and shows after every matchday which clubs and players are beating expectations.", "Diese Website rechnet grosse europäische Ligen voraus und zeigt nach jedem Spieltag, welche Klubs und Spieler die Erwartung schlagen.", "Questo sito prevede i grandi campionati europei e dopo ogni giornata mostra quali club e giocatori superano le attese.")>
            {leagues().map(|r| view! { <a class="pill" href=at(r.id, "home", "")>{r.name}</a> }).collect_view()}
        </Hero>
        {glances().iter().map(|g| view! { <League g=g/> }).collect_view()}
    }
}
