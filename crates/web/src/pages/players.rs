use crate::browser::flip;
use crate::data::{by_diff, db, diff, ids, name, site};
use crate::fmt::{fold, num, plural, signed, tone};
use crate::i18n::pick;
use crate::parts::{Choice, Crest};
use crate::router::href;
use crate::t;
use crate::words::{conceded, position};
use leptos::html::Ul;
use leptos::prelude::*;
use model::site::SitePlayer;

#[component]
pub fn Players() -> impl IntoView {
    super::person::warm();
    let query = RwSignal::new(String::new());
    let team = RwSignal::new(String::new());
    let role = RwSignal::new("");
    // Where most scorers have no forecast, the list starts with the goals.
    let scorers = || site().players.iter().filter(|p| !p.left && p.goals.unwrap_or(0) > 0);
    let sparse = scorers().filter(|p| p.projection.rates.is_some()).count() * 2 < scorers().count();
    let sort = RwSignal::new(if sparse { "goals" } else { "above" });
    let limit = RwSignal::new(12usize);
    let list = NodeRef::<Ul>::new();
    let found = Memo::new(move |_| {
        let q = fold(query.get().trim());
        let (t, r, s) = (team.get(), role.get(), sort.get());
        let mut v: Vec<&'static str> = site().players.iter().filter(|p| !p.left && (t.is_empty() || p.team == t) && (r.is_empty() || p.position.as_deref() == Some(r)) && (q.is_empty() || db().folded[p.id.as_str()].contains(&q))).map(|p| p.id.as_str()).collect();
        let key = |id: &str| { let p = crate::data::player(id).expect("listed"); match s { "goals" => f64::from(p.goals.unwrap_or(0)), "below" => -diff(p).unwrap_or(99.), _ => diff(p).unwrap_or(-99.) } };
        v.sort_by(|a, b| key(b).total_cmp(&key(a)));
        v
    });
    let change = move |f: Box<dyn FnOnce()>| flip(list.get_untracked().map(|l| (*l).clone().into()), move || { limit.set(12); f() });
    let shown = move || found.with(|f| f.iter().take(limit.get()).copied().collect::<Vec<_>>());
    let heading = match by_diff().first() {
        _ if sparse => pick("Players.", "Spieler.", "Giocatori.").into_any(),
        Some(star) => {
            let goals = plural(star.goals.unwrap_or(0) as usize, pick("goal", "Tor", "gol"), pick("goals", "Tore", "gol")).replace(' ', "\u{a0}");
            let expected = num(star.projection.rates.as_ref().map_or(0., |r| r.expected_goals), 0);
            // Keeps the name on one line. A name too long for a phone still wraps, which a non-breaking space would prevent.
            view! { <span style="display:inline-block">{star.name.clone()}"."</span>" "{t!("{goals}. {expected}\u{a0}predicted.", "{goals}. Erwartet:\u{a0}{expected}.", "{goals}. Previsti:\u{a0}{expected}.")} }.into_any()
        }
        None => pick("Players.", "Spieler.", "Giocatori.").into_any(),
    };
    let card = |p: &'static SitePlayer| {
        let d = diff(p);
        let keeper = p.position.as_deref() == Some("GK");
        let sub = match (&p.projection.rates, keeper) {
            (_, true) => conceded(p),
            (Some(r), _) => { let e = num(r.expected_goals, 1); t!("{e} predicted", "{e} erwartet", "{e} previsti") }
            _ => pick("No clear data", "Keine klaren Daten", "Dati non chiari").into(),
        };
        view! {
            <li data-key=&p.id><a class="tile" href=href("player", &p.id)>
                <Crest id=p.team.clone()/>
                <span class="name">{p.name.clone()}<small>{position(p.position.as_deref())}</small></span>
                <span class="goals">{if keeper { p.apps } else { p.goals }.map_or("\u{2013}".into(), |n| n.to_string())}<small>{if keeper { pick("games", "Spiele", "partite") } else { pick("goals", "Tore", "gol") }}</small></span>
                <span class="against">{d.map(|d| view! { <b class=format!("diff {}", tone(d, 0.5))>{signed(d, 1)}</b> })}<small>{sub}</small></span>
            </a></li>
        }
    };
    view! {
        <header class="wrap opening">
            <h1 tabindex="-1">{heading}</h1>
            <p class="lead"><a class="more" href=crate::router::to("duel", "")>{pick("Put a player against any club", "Einen Spieler gegen jeden Klub antreten lassen", "Metti un giocatore contro ogni club")}</a></p>
            <super::notable::Standouts/>
            <div class="filters">
                <input type="search" aria-label=pick("Search players", "Spieler suchen", "Cerca giocatori") placeholder=pick("Search players", "Spieler suchen", "Cerca giocatori") prop:value=query on:input=move |e| { query.set(event_target_value(&e)); limit.set(12); }/>
                <select aria-label=pick("Club", "Klub", "Club") on:change=move |e| { let v = event_target_value(&e); change(Box::new(move || team.set(v))) }>
                    <option value="">{pick("All clubs", "Alle Klubs", "Tutti i club")}</option>{ids().map(|id| view! { <option value=id>{name(id)}</option> }).collect_view()}
                </select>
                <select aria-label=pick("Position", "Position", "Ruolo") on:change=move |e| { let v = event_target_value(&e); change(Box::new(move || role.set(["FW", "MF", "DF", "GK"].into_iter().find(|r| *r == v).unwrap_or("")))) }>
                    <option value="">{pick("All positions", "Alle Positionen", "Tutti i ruoli")}</option>{["FW", "MF", "DF", "GK"].map(|r| view! { <option value=r>{position(Some(r))}</option> }).collect_view()}
                </select>
            </div>
            <Choice label=pick("Order", "Reihenfolge", "Ordine") options=vec![("above", pick("Above", "Darüber", "Sopra")), ("below", pick("Below", "Darunter", "Sotto")), ("goals", pick("Goals", "Tore", "Gol"))] value=sort on_pick=move |v| change(Box::new(move || sort.set(v)))/>
        </header>
        <section class="wrap">
            {move || found.with(Vec::is_empty).then(|| view! { <p class="lead center">{pick("Nobody matches. Try another name.", "Nichts gefunden. Probier einen anderen Namen.", "Nessun risultato. Prova un altro nome.")}</p> })}
            <ul class="people" node_ref=list><For each=shown key=|id| *id children=move |id| crate::data::player(id).map(card)/></ul>
            <p class="center"><button type="button" class="pill quiet" hidden=move || found.with(Vec::len) <= limit.get() on:click=move |_| limit.update(|l| *l += 24)>{pick("Show more", "Mehr anzeigen", "Mostra altri")}</button></p>
        </section>
    }
}
