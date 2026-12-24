//! All competitions at a glance.
use crate::data::glances;
use crate::fmt::{day, num, ordinal, percent, signed};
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
    let (points, ahead) = (num(g.leader.value, 0), signed(g.surprise.value, 0));
    view! {
        <article class="glance">
            <h2><a href=at(&g.league, "home", "")>{league(g)}</a></h2>
            <p>{t!("After {k} matchdays", "Nach {k} Spieltagen", "Dopo {k} giornate")}</p>
            <ul>
                {fact(pick("Leader", "Spitze", "In testa"), &g.leader, t!("{points} pts", "{points} Pkt.", "{points} pt"))}
                {fact(pick("Title favourite", "Titelfavorit", "Favorita"), &g.favourite, percent(g.favourite.value))}
                {fact(pick("Biggest surprise", "Grösste Überraschung", "La sorpresa"), &g.surprise, t!("{ahead} pts", "{ahead} Pkt.", "{ahead} pt"))}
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

/// The visitor's club: its place, the chance that is still most open and the next game.
fn my_club() -> Option<impl IntoView> {
    use model::site::ClubChance::*;
    let (league, id) = super::team::favourite()?;
    let g = glances().iter().find(|g| g.league == league)?;
    let team = g.clubs.iter().find(|c| c.id == id)?;
    let update = g.club_updates.get(&id)?;
    let place = { let (n, o, points) = (team.value as usize, ordinal(team.value as usize), update.points); t!("{o}, {points} points", "Platz {n}, {points} Punkte", "{n}º posto, {points} punti") };
    let chance = match update.chance {
        Title => pick("for the title", "für den Titel", "per il titolo"),
        TopFour => pick("for the top 4", "für die Top 4", "per le prime 4"),
        Relegation => pick("to go down", "für den Abstieg", "di retrocedere"),
    };
    let change = update.change.filter(|d| d.abs() >= 1.).map(|d| {
        let better = (d > 0.) == (update.chance != Relegation);
        let since = pick("percentage points since the matchday before", "Prozentpunkte seit dem Spieltag davor", "punti percentuali dalla giornata precedente");
        view! { " "<b class=if better { "above" } else { "below" } title=since>{signed(d, 0)}<span class="sr">" "{since}</span></b> }
    });
    let next = update.next.as_ref().and_then(|m| {
        let opponent = club(g.clubs.iter().find(|c| c.id == m.opponent)?);
        let (date, win) = (day(&m.date), percent(m.win));
        Some(view! { <a href=at(&league, "match", &m.slug)><span>
            <strong>{t!("Against {opponent}", "Gegen {opponent}", "Contro {opponent}")}</strong>
            <small>{t!("{date}, win {win}", "{date}, Sieg {win}", "{date}, vittoria {win}")}</small>
        </span></a> })
    });
    Some(view! { <aside class="wrap" aria-label=pick("My club", "Mein Klub", "La mia squadra")><div class="my-club">
        <a href=at(&league, "team", &team.slug)><Crest id=team.id.clone()/><span><strong>{club(team)}</strong><small>{place}</small></span></a>
        <p><strong>{percent(update.probability)}{change}</strong><small>{chance}</small></p>
        {next}
    </div></aside> })
}

/// Right calls in all leagues, with the way to the details.
fn record() -> Option<impl IntoView> {
    let (hits, n) = glances().iter().filter_map(|g| g.record).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
    (n > 0).then(|| view! {
        <p class="wrap center lead calls-total">{t!("The model was right in {hits} of {n} games this season. ", "In {hits} von {n} Spielen dieser Saison lag das Modell richtig. ", "In questa stagione il modello ha visto giusto in {hits} partite su {n}. ")}
            <a class="more" href=format!("{}?record", at("serie-a", "forecast", ""))>{pick("Track record", "Zur Bilanz", "Il bilancio")}</a></p>
    })
}

#[component]
pub fn Overview() -> impl IntoView {
    view! {
        <super::opening::Opening/>
        <Films/>
        {my_club()}
        {record()}
        <div class="competition-grid wrap">{glances().iter().map(|g| view! { <League g=g/> }).collect_view()}</div>
    }
}
