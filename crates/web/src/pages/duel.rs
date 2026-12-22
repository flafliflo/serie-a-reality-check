use super::Missing;
use crate::data::{by_diff, db, ids, name, player, remaining, site};
use crate::fmt::{fold, num, percent, signed};
use crate::i18n::{article, pick};
use crate::matchup::{Outcome, Venue, matchup};
use crate::parts::{Choice, Crest, Rolling};
use crate::router::{duel, replace};
use crate::t;
use leptos::html::Input;
use leptos::prelude::*;
use model::site::SitePlayer;

/// Search field with a list of players.
#[component]
fn Picker(chosen: RwSignal<&'static SitePlayer>) -> impl IntoView {
    let query = RwSignal::new(None::<String>);
    let active = RwSignal::new(0usize);
    let input = NodeRef::<Input>::new();
    let options = Memo::new(move |_| {
        let Some(q) = query.get() else { return vec![] };
        let words: Vec<String> = fold(&q).split_whitespace().map(String::from).collect();
        let mut v: Vec<&'static str> = site().players.iter().filter(|p| !p.left && words.iter().all(|w| db().folded[p.id.as_str()].contains(w) || fold(&name(&p.team)).contains(w))).map(|p| p.id.as_str()).collect();
        v.sort_by_key(|id| std::cmp::Reverse(player(id).and_then(|p| p.goals)));
        v.truncate(7);
        v
    });
    let choose = move |id: Option<&&'static str>| {
        if let Some(p) = id.and_then(|id| player(id)) {
            chosen.set(p);
            query.set(None);
            if let Some(i) = input.get_untracked() {
                let _ = i.blur();
            }
        }
    };
    view! {
        <div class="picker">
            <input node_ref=input role="combobox" autocomplete="off" spellcheck="false" aria-label=pick("Player", "Spieler", "Giocatore") aria-expanded=move || query.get().is_some().to_string() aria-controls="picker-list" aria-autocomplete="list"
                aria-activedescendant=move || format!("picker-{}", active.get())
                prop:value=move || query.get().unwrap_or_else(|| chosen.get().name.clone()) placeholder=pick("Player or club", "Spieler oder Klub", "Giocatore o club")
                on:focus=move |_| { query.set(Some(String::new())); active.set(0); } on:blur=move |_| query.set(None)
                on:input=move |e| { query.set(Some(event_target_value(&e))); active.set(0); }
                on:keydown=move |e| {
                    let n = options.with(Vec::len).max(1);
                    match e.key().as_str() {
                        "ArrowDown" => { e.prevent_default(); active.update(|a| *a = (*a + 1) % n); }
                        "ArrowUp" => { e.prevent_default(); active.update(|a| *a = (*a + n - 1) % n); }
                        "Enter" => { e.prevent_default(); let list = options.get(); choose(list.get(active.get())); }
                        "Escape" => query.set(None),
                        _ => {}
                    }
                }/>
            {move || query.get().is_some().then(|| view! {
                <ul id="picker-list" role="listbox" aria-label=pick("Players", "Spieler", "Giocatori")>
                    {options.get().into_iter().enumerate().filter_map(|(i, id)| { let p = player(id)?; Some(view! {
                        <li id=format!("picker-{i}") role="option" aria-selected=move || (active.get() == i).to_string() on:pointerdown=move |e| { e.prevent_default(); choose(Some(&id)); } on:pointerenter=move |_| active.set(i)><Crest id=p.team.clone()/>{p.name.clone()}<small>{name(&p.team)}</small></li>
                    }) }).collect_view()}
                    {move || options.with(Vec::is_empty).then(|| view! { <li class="none">{pick("Nobody found. Try a surname.", "Niemand gefunden. Versuch es mit dem Nachnamen.", "Nessuno trovato. Prova con il cognome.")}</li> })}
                </ul>
            })}
        </div>
    }
}

/// The big number for one player, one opponent and one venue, with a list of all opponents.
#[component]
pub fn DuelBoard(#[prop(into)] who: Signal<&'static SitePlayer>, #[prop(optional_no_strip)] start: Option<(String, Venue)>) -> impl IntoView {
    let next = remaining(&who.get_untracked().team).first().map(|m| if m.home == who.get_untracked().team { (m.away.clone(), Venue::Home) } else { (m.home.clone(), Venue::Away) });
    let (first, at) = start.or(next).unwrap_or_else(|| (ids().next().unwrap_or("").into(), Venue::Home));
    let known = ids().find(|id| *id == first).unwrap_or("");
    let rival = RwSignal::new(known);
    let venue = RwSignal::new(at.code());
    // A player cannot face the own club.
    let against = Memo::new(move |_| { let t = who.get().team.as_str(); if rival.get() == t || rival.get().is_empty() { ids().find(|id| *id != t).unwrap_or("") } else { rival.get() } });
    let at = Signal::derive(move || if venue.get() == "home" { Venue::Home } else { Venue::Away });
    let m = Signal::derive(move || matchup(who.get(), against.get(), at.get()));
    let sentence = move || {
        let (p, us) = (who.get(), name(&who.get().team));
        match m.get().outcome {
            Outcome::Keeper => { let a = article(&p.team, false); t!("chance that {us} keep a clean sheet", "Chance, dass {us} ohne Gegentor bleibt", "probabilità che {a} non subisca gol") }
            Outcome::Goals { .. } => t!("chance of scoring, if they play", "Chance auf ein Tor, falls er spielt", "probabilità di segnare, se gioca"),
            Outcome::Unknown => t!("no clear statistics, so no prediction", "keine klaren Statistiken, also keine Prognose", "senza statistiche chiare, nessuna previsione"),
        }
    };
    let detail = move || match m.get().outcome {
        Outcome::Goals { low, high, factor, .. } => {
            let (l, h, f) = (percent(low), percent(high), signed((factor - 1.) * 100., 0));
            let us = name(&who.get().team);
            t!("Realistic range: {l} to {h}. Goals expected for {us}: {f}% against an average game.", "Realistisch: {l} bis {h}. Tore von {us}: {f}% gegenüber einem Durchschnittsspiel.", "Intervallo realistico: da {l} a {h}. Gol attesi per {us}: {f}% rispetto a una partita media.")
        }
        Outcome::Keeper => { let c = num(m.get().view.conceded, 1); t!("{c} goals against expected. This rates the whole defence.", "{c} Gegentore erwartet. Das bewertet die ganze Abwehr.", "{c} gol subiti attesi. È un giudizio su tutta la difesa.") }
        Outcome::Unknown => String::new(),
    };
    let rows = move || {
        let p = who.get();
        let mut v: Vec<(&'static str, f64)> = ids().filter(|id| *id != p.team).map(|id| (id, matchup(p, id, at.get()).chance)).collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        let most = v.first().map_or(1., |x| x.1).max(0.01);
        v.into_iter().map(|(id, c)| view! {
            <li><button type="button" aria-pressed=move || (against.get() == id).to_string() on:click=move |_| rival.set(id)><Crest id=id/><span class="name">{name(id)}</span><span class="lane" aria-hidden="true"><i style=format!("width:{:.1}%", c / most * 100.)></i></span><span class="num">{percent(c)}</span></button></li>
        }).collect_view()
    };
    view! {
        <div class="duel">
            <div class="versus"><Crest id=who.get_untracked().team.clone()/>
                <p class="huge">{move || if matches!(m.get().outcome, Outcome::Unknown) { view! { "\u{2013}" }.into_any() } else { view! { <Rolling value=Signal::derive(move || m.get().chance)/> }.into_any() }}</p>
                {move || view! { <Crest id=against.get()/> }}</div>
            <p class="lead center" aria-live="polite">{sentence}<br/>{move || { let r = name(against.get()); if venue.get() == "home" { t!("at home to {r}", "zu Hause gegen {r}", "in casa contro {r}") } else { t!("away at {r}", "auswärts gegen {r}", "in trasferta contro {r}") } }}</p>
            <Choice label=pick("Venue", "Spielort", "Campo") options=vec![("home", pick("Home", "Zu Hause", "In casa")), ("away", pick("Away", "Auswärts", "In trasferta"))] value=venue on_pick=move |v| venue.set(v)/>
            <p class="fine center">{detail}</p>
            <ol class="odds rivals">{rows}</ol>
        </div>
    }
}

#[component]
pub fn Duel(args: Vec<String>) -> impl IntoView {
    let first = match args.first() {
        Some(id) => player(id),
        None => by_diff().first().copied(),
    };
    let Some(first) = first else { return view! { <Missing/> }.into_any() };
    let chosen = RwSignal::new(first);
    let start = args.get(1).map(|o| (o.clone(), if args.get(2).is_some_and(|v| v == "away") { Venue::Away } else { Venue::Home }));
    let start = StoredValue::new(start);
    view! {
        <header class="wrap opening">
            <h1 tabindex="-1">{pick("One player. One opponent.", "Ein Spieler. Ein Gegner.", "Un giocatore. Un avversario.")}</h1>
            <Picker chosen=chosen/>
        </header>
        <section class="wrap narrow">{move || {
            let p = chosen.get();
            let from = start.try_update_value(Option::take).flatten();
            if from.is_none() && args.first() != Some(&p.id) {
                replace(&duel(&p.id, "", "").trim_end_matches('/').to_string());
            }
            view! { <DuelBoard who=Signal::derive(move || p) start=from/> }
        }}</section>
    }.into_any()
}
