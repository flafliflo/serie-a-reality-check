//! All competitions at a glance.
use crate::data::glances;
use crate::fmt::{day, num, percent, signed};
use crate::hero::Films;
use crate::i18n::{lang, pick};
use crate::parts::Crest;
use crate::router::at;
use crate::t;
use leptos::prelude::*;
use model::site::{Glance, NextGame, Place};

pub fn club(p: &'static Place) -> &'static str {
    model::text::club(&p.id, &p.name, lang() as usize)
}

pub fn league(g: &Glance) -> &'static str {
    crate::router::leagues().find(|l| l.0 == g.league).map_or("", |l| l.1)
}

#[component]
fn NextUp(g: &'static Glance, n: &'static NextGame) -> impl IntoView {
    view! {
        <a class="glance-game" href=at(&g.league, "match", &n.slug)>
            <small>{pick("Next big game", "Nächstes grosses Spiel", "Prossima grande partita")}" · "{day(&n.date)}</small>
            <strong>{club(&n.home)}" – "{club(&n.away)}</strong>
        </a>
    }
}

#[component]
fn League(g: &'static Glance) -> impl IntoView {
    let fact = |label: &'static str, p: &'static Place, value: String| view! {
        <li><a href=at(&g.league, "team", &p.slug)><small>{label}</small><Crest id=p.id.clone()/><strong>{club(p)}</strong><span>{value}</span></a></li>
    };
    let k = g.matchday;
    let points = num(g.leader.value, 0);
    view! {
        <article class="glance">
            <h2><a href=at(&g.league, "home", "")>{league(g)}</a></h2>
            <p>{t!("After {k} matchdays", "Nach {k} Spieltagen", "Dopo {k} giornate")}</p>
            <ul>
                {fact(pick("Leader", "Spitze", "In testa"), &g.leader, t!("{points} pts", "{points} Pkt.", "{points} pt"))}
                {fact(pick("Title favourite", "Titelfavorit", "Favorita"), &g.favourite, percent(g.favourite.value))}
                {fact(pick("Biggest surprise", "Grösste Überraschung", "La sorpresa"), &g.surprise, signed(g.surprise.value, 0))}
            </ul>
            {g.next.as_ref().map(|n| view! { <NextUp g=g n=n/> })}
        </article>
    }
}

#[component]
pub(super) fn Stadium() -> impl IntoView {
    use crate::approach::{FILMS, FilmCredits};
    let now = js_sys::Date::new_0();
    let january = js_sys::Date::new(&now);
    january.set_utc_month(0);
    january.set_utc_date(1);
    let day = ((now.get_time() - january.get_time()) / 86_400_000.).round() as usize;
    let films: Vec<_> = FILMS.iter().filter(|f| f.ready).collect();
    films.get(day % films.len().max(1)).map(|&film| {
        let ground = crate::flight::venue(film.id).1;
        let game = glances().iter().filter_map(|g| Some((g, g.home_games.get(film.id)?))).max_by_key(|(_, (date, _))| date);
        view! {
            <section class="stadium dark">
                <video poster=format!("./films/{}.webp", film.id) data-film=film.id muted playsinline loop preload="none" aria-hidden="true"></video>
                <div class="stadium-copy">
                    <h2>{pick("Fly into the stadium", "Ins Stadion fliegen", "In volo sullo stadio")}</h2>
                    <p>{ground}</p>
                    {game.map(|(g, (_, slug))| view! { <a class="pill" href=at(&g.league, "match", slug)>{pick("Latest home game", "Zum letzten Heimspiel", "Ultima partita in casa")}</a> })}
                </div>
                <details><summary>{pick("Film credits", "Filmquellen", "Crediti del film")}</summary><FilmCredits film=film/></details>
            </section>
        }
    })
}

#[component]
pub fn Overview() -> impl IntoView {
    view! {
        <super::opening::Opening/>
        <Films/>
        <div class="competition-grid wrap">{glances().iter().map(|g| view! { <League g=g/> }).collect_view()}</div>
    }
}
