//! Finds clubs, players and games of every competition. The list is loaded when somebody opens the search.
use crate::fmt::{day, fold};
use crate::i18n::{lang, pick};
use crate::parts::Crest;
use crate::router::at;
use leptos::{html, prelude::*};
use model::site::Index;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;

/// How many results are shown.
const SHOWN: usize = 8;

#[derive(Clone, PartialEq)]
struct Entry {
    /// Clubs come before players, players before games.
    kind: u8,
    text: String,
    small: String,
    crests: Vec<String>,
    url: String,
    /// Games: how far away. The next one comes first, then the later ones, then the past ones from the latest back.
    order: i64,
    /// The words that are searched, folded.
    words: Vec<String>,
}

fn words(text: &str) -> Vec<String> {
    fold(text).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect()
}

/// Days since 1970.
fn days(date: &str) -> i64 {
    (js_sys::Date::parse(date) / 86_400_000.) as i64
}

fn entries(all: &[Index]) -> Vec<Entry> {
    let today = (js_sys::Date::now() / 86_400_000.) as i64;
    let mut out = vec![];
    for x in all {
        let names: Vec<&str> = x.clubs.iter().map(|(id, name, _)| model::text::club(id, name, lang() as usize)).collect();
        for ((id, plain, slug), name) in x.clubs.iter().zip(&names) {
            let mut w = words(name);
            w.extend(words(plain));
            out.push(Entry { kind: 0, text: name.to_string(), small: x.name.clone(), crests: vec![id.clone()], url: at(&x.league, "team", slug), order: 0, words: w });
        }
        for (name, club, slug) in &x.players {
            out.push(Entry { kind: 1, text: name.clone(), small: names[*club].into(), crests: vec![x.clubs[*club].0.clone()], url: at(&x.league, "player", slug), order: 0, words: words(name) });
        }
        for (home, away, date, slug) in &x.games {
            let text = format!("{} \u{2013} {}", names[*home], names[*away]);
            let mut w = words(&text);
            w.extend(words(&format!("{} {}", x.clubs[*home].1, x.clubs[*away].1)));
            let away_by = days(date) - today;
            let order = if away_by < 0 { 100_000 - away_by } else { away_by };
            out.push(Entry { kind: 2, order, small: format!("{}, {}", x.name, day(date)), text, crests: vec![x.clubs[*home].0.clone(), x.clubs[*away].0.clone()], url: at(&x.league, "match", slug), words: w });
        }
    }
    out
}

/// Every typed word must begin a word of the entry. Names that begin with the first word come first.
fn search(all: &[Entry], typed: &str) -> Vec<Entry> {
    let asked = words(typed);
    let Some(first) = asked.first() else { return vec![] };
    let mut found: Vec<(&Entry, bool)> = all.iter().filter(|e| asked.iter().all(|a| e.words.iter().any(|w| w.starts_with(a.as_str())))).map(|e| (e, e.words[0].starts_with(first.as_str()))).collect();
    found.sort_by_key(|(e, begins)| (e.kind, e.kind < 2 && !begins, e.order));
    found.into_iter().take(SHOWN).map(|(e, _)| e.clone()).collect()
}

#[component]
pub fn Search() -> impl IntoView {
    let dialog = NodeRef::<html::Dialog>::new();
    let field = NodeRef::<html::Input>::new();
    let list = StoredValue::new(Vec::<Entry>::new());
    let (loaded, failed) = (RwSignal::new(false), RwSignal::new(false));
    let (query, active) = (RwSignal::new(String::new()), RwSignal::new(0usize));
    let found = Memo::new(move |_| if loaded.get() { list.with_value(|l| search(l, &query.get())) } else { vec![] });
    let close = move || if let Some(d) = dialog.get_untracked() { d.close(); };
    let open = move || {
        let Some(d) = dialog.get_untracked().filter(|d| !d.open()) else { return };
        let _ = d.show_modal();
        if let Some(f) = field.get_untracked() { f.select(); }
        if loaded.get_untracked() { return }
        failed.set(false);
        spawn_local(async move {
            let read = crate::fetch("", "search").await.ok().and_then(|text| serde_json::from_str::<Vec<Index>>(&text).ok());
            // The reader may have changed the language, which draws the page again.
            match read {
                Some(all) => { if list.try_set_value(entries(&all)).is_none() { loaded.try_set(true); } }
                None => { failed.try_set(true); }
            }
        });
    };
    // "/" opens the search, as on many sites.
    let key = window_event_listener(leptos::ev::keydown, move |e| {
        let typing = e.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()).is_some_and(|t| matches!(t.tag_name().as_str(), "INPUT" | "SELECT" | "TEXTAREA"));
        if e.key() == "/" && !typing && !e.ctrl_key() && !e.meta_key() && !e.alt_key() {
            e.prevent_default();
            open();
        }
    });
    on_cleanup(move || key.remove());
    let label = pick("Search", "Suche", "Cerca");
    let hint = pick("Club, player or game", "Klub, Spieler oder Spiel", "Club, giocatore o partita");
    view! {
        <button type="button" class="theme" aria-label=label title=label aria-haspopup="dialog" on:click=move |_| open()>
            <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.700" stroke-linecap="round" aria-hidden="true"><circle cx="8.500" cy="8.500" r="5.500"/><path d="M12.700 12.700 17 17"/></svg>
        </button>
        <dialog class="search" node_ref=dialog aria-label=label on:click=move |e| if e.target() == e.current_target() { close(); }>
            <div class="search-box">
                <input type="search" node_ref=field placeholder=hint aria-label=hint autocomplete="off" spellcheck="false" role="combobox" aria-autocomplete="list" aria-controls="found" aria-expanded=move || found.with(|f| !f.is_empty()).to_string()
                    aria-activedescendant=move || found.with(|f| !f.is_empty()).then(|| format!("found-{}", active.get()))
                    prop:value=query on:input=move |e| { query.set(event_target_value(&e)); active.set(0); }
                    on:keydown=move |e| {
                        let n = found.with(Vec::len).max(1);
                        match e.key().as_str() {
                            "ArrowDown" => { e.prevent_default(); active.update(|a| *a = (*a + 1) % n); }
                            "ArrowUp" => { e.prevent_default(); active.update(|a| *a = (*a + n - 1) % n); }
                            "Enter" => if let Some(a) = document().query_selector(&format!("#found-{} a", active.get())).ok().flatten().and_then(|a| a.dyn_into::<web_sys::HtmlElement>().ok()) { e.prevent_default(); a.click(); },
                            _ => {}
                        }
                    }/>
                <button type="button" class="link" on:click=move |_| close()>{pick("Close", "Schliessen", "Chiudi")}</button>
            </div>
            <ul id="found" role="listbox" aria-label=label>{move || found.get().into_iter().enumerate().map(|(i, e)| view! {
                <li id=format!("found-{i}") role="option" aria-selected=move || (active.get() == i).to_string() on:pointerenter=move |_| active.set(i)>
                    <a href=e.url tabindex="-1" on:click=move |_| close()><span class="crests">{e.crests.into_iter().map(|id| view! { <Crest id=id/> }).collect_view()}</span><span>{e.text}</span><small>{e.small}</small></a>
                </li>
            }).collect_view()}</ul>
            <p class="fine" role="status">{move || if failed.get() {
                pick("The search could not be loaded. Close it and try again.", "Die Suche konnte nicht geladen werden. Schliesse sie und versuche es nochmals.", "Impossibile caricare la ricerca. Chiudi e riprova.")
            } else if query.with(|q| words(q).is_empty()) {
                pick("Type two clubs to find their game.", "Mit zwei Klubs findest du ihr Spiel.", "Scrivi due club per trovare la loro partita.")
            } else if !loaded.get() {
                pick("Loading", "Wird geladen", "Caricamento")
            } else if found.with(Vec::is_empty) {
                pick("Nothing found. Try a surname.", "Nichts gefunden. Probier den Nachnamen.", "Nessun risultato. Prova con il cognome.")
            } else { "" }}</p>
        </dialog>
    }
}
