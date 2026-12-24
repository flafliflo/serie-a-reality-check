//! Calciometro: the website, running entirely in the browser.
mod analysis;
mod approach;
mod arrival;
mod browser;
mod buzz;
mod chart;
mod clips;
mod data;
mod eleven;
mod film;
mod flight;
mod fmt;
mod hero;
mod i18n;
mod live;
mod matchup;
mod notable;
mod pages;
mod parts;
mod replay;
mod router;
mod scene;
mod search;
mod shots;
mod showdown;
mod sim;
mod stage;
mod tour;
mod words;

use i18n::{LANGUAGES, code, lang, lang_signal, pick, set_lang, storage};
use leptos::prelude::*;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

/// Address of a data file of a competition, as the builder wrote it into the page. Not every competition has all of them.
pub fn file(league: &str, what: &str) -> Option<String> {
    let get = |from: &JsValue, key: &str| js_sys::Reflect::get(from, &key.into()).ok().filter(|v| !v.is_undefined());
    get(&get(&get(&window(), "files")?, league)?, what)?.as_string()
}

pub async fn fetch(league: &str, what: &str) -> Result<String, JsValue> {
    let url = file(league, what).ok_or("no address")?;
    let response: web_sys::Response = JsFuture::from(window().fetch_with_str(&url)).await?.dyn_into()?;
    if !response.ok() {
        return Err(response.status().into());
    }
    JsFuture::from(response.text()?).await?.as_string().ok_or_else(|| "no text".into())
}

/// Whether the loaded competition has something to show there.
fn has(page: &str) -> bool {
    match page {
        "transfers" => !data::site().transfers.is_empty(),
        "moments" => data::rules().id == "serie-a",
        _ => true,
    }
}

/// The menu. The front page has none, there the competitions are the menu.
fn nav() -> Vec<(&'static str, &'static str)> {
    if data::cup().is_some() {
        return vec![("season", pick("Table", "Tabelle", "Classifica")), ("matches", pick("Games", "Spiele", "Partite")), ("forecast", pick("Forecast", "Prognose", "Previsione"))];
    }
    if !data::ready() {
        return vec![];
    }
    let all = vec![
        ("season", pick("Season", "Saison", "Stagione")),
        ("matches", pick("Games", "Spiele", "Partite")),
        ("forecast", pick("Forecast", "Prognose", "Previsione")),
        ("players", pick("Players", "Spieler", "Giocatori")),
        ("transfers", pick("Transfers", "Transfers", "Mercato")),
        ("moments", pick("Moments", "Momente", "Momenti")),
    ];
    all.into_iter().filter(|(page, _)| has(page)).collect()
}

/// Pages that begin with a dark picture under the menu.
fn over(page: &str) -> bool {
    page == "home" || page == "overview" || (data::ready() && matches!(page, "moments" | "matches"))
}

/// Where the numbers come from, for the last lines of every page.
fn origin() -> String {
    let cup = data::cup();
    let season = if let Some(c) = cup { Some(&c.season) } else if data::ready() { Some(&data::site().season) } else { data::glances().first().map(|g| &g.season) }.map_or(String::new(), |s| s.replace('-', "/"));
    let (sources, league) = match data::ready().then(data::rules) {
        None if cup.is_some() => ("OpenLigaDB (ODbL), openfootball", "UEFA"),
        Some(r) if r.id == "serie-a" => ("Wikipedia (CC BY-SA 4.0), openfootball, Highlightly", "Lega Serie A"),
        Some(r) => ("OpenLigaDB (ODbL), Wikipedia (CC BY-SA 4.0), openfootball", r.name),
        None => ("Wikipedia (CC BY-SA 4.0), OpenLigaDB (ODbL), openfootball, Highlightly", ""),
    };
    if league.is_empty() {
        return t!("Season {season}. Estimates, not betting advice. Data: {sources}. An independent fan project without ties to any league or club.", "Saison {season}. Schätzungen, keine Wetttipps. Daten: {sources}. Ein unabhängiges Fanprojekt ohne Verbindung zu einer Liga oder einem Klub.", "Stagione {season}. Stime, non consigli sulle scommesse. Dati: {sources}. Progetto indipendente di un tifoso, non legato ad alcuna lega né ad alcun club.");
    }
    t!("Season {season}. Estimates, not betting advice. Data: {sources}. An independent fan project without ties to the {league} or any club.", "Saison {season}. Schätzungen, keine Wetttipps. Daten: {sources}. Ein unabhängiges Fanprojekt ohne Verbindung zur {league} oder zu einem Klub.", "Stagione {season}. Stime, non consigli sulle scommesse. Dati: {sources}. Progetto indipendente di un tifoso, non legato alla {league} né ad alcun club.")
}

/// When the numbers on the page last changed.
fn updated() -> Option<String> {
    let stamp = if let Some(c) = data::cup() { &c.updated } else if data::ready() { &data::site().updated } else { data::glances().iter().map(|g| &g.updated).filter(|u| u.contains('T')).max()? };
    let when = fmt::moment(stamp)?;
    Some(if stamp.contains('T') { t!("Data as of {when}.", "Stand der Daten: {when}.", "Dati aggiornati al {when}.") } else { t!("Results up to {when}.", "Ergebnisse bis {when}.", "Risultati fino al {when}.") })
}

/// Moves the keyboard focus to the first element that fits.
fn focus(selector: &str) {
    if let Some(el) = document().query_selector(selector).ok().flatten().and_then(|el| el.dyn_into::<web_sys::HtmlElement>().ok()) {
        let _ = el.focus();
    }
}

fn dark() -> bool {
    let root = document().document_element();
    match root.and_then(|r| r.get_attribute("data-theme")).as_deref() {
        Some(t) => t == "dark",
        None => window().match_media("(prefers-color-scheme: dark)").ok().flatten().is_some_and(|m| m.matches()),
    }
}

#[component]
fn Theme() -> impl IntoView {
    let night = RwSignal::new(dark());
    let label = move || if night.get() { pick("Light mode", "Helles Design", "Tema chiaro") } else { pick("Dark mode", "Dunkles Design", "Tema scuro") };
    view! {
        <button type="button" class="theme" aria-label=label title=label on:click=move |_| {
            let next = if night.get_untracked() { "light" } else { "dark" };
            if let Some(r) = document().document_element() {
                let _ = r.set_attribute("data-theme", next);
            }
            if let Some(s) = storage() {
                let _ = s.set_item("theme", next);
            }
            night.set(next == "dark");
        }><svg viewBox="0 0 20 20" aria-hidden="true"><circle cx="10" cy="10" r="7" fill="none" stroke="currentColor" stroke-width="1.500"/><path d="M10 3a7 7 0 0 1 0 14z" fill="currentColor"/></svg></button>
    }
}

/// The tab a page belongs to.
fn tab_of(page: &str) -> &str {
    match page {
        "team" => "season",
        "match" => "matches",
        "player" => "players",
        page => page,
    }
}

/// On a phone the main pages lie at the thumb, everything else under "More".
#[component]
fn TabBar(page: Memo<String>, menu: RwSignal<bool>) -> impl IntoView {
    let mut tabs = nav();
    if tabs.is_empty() {
        return ().into_any();
    }
    let rest = tabs.split_off(tabs.len().min(4));
    let more = data::ready().then(|| {
        let mut all = rest;
        all.push(("duel", pick("Player against opponent", "Spieler gegen Gegner", "Giocatore contro avversario")));
        all.push(("method", pick("Method and sources", "Methode und Quellen", "Metodo e fonti")));
        all
    });
    let ids: Vec<_> = more.iter().flatten().map(|x| x.0).collect();
    let drawing = |id: &str| view! { <svg viewBox="0 0 24 24" aria-hidden="true"><path d=model::text::icon(id)/></svg> };
    view! {
        <nav class="tabbar" class:over=move || over(&page.get()) aria-label=pick("Main", "Hauptmenü", "Menu principale")>
            {tabs.into_iter().map(|(id, text)| view! { <a href=router::to(id, "") aria-current=move || (!menu.get() && tab_of(&page.get()) == id).then_some("page")>{drawing(id)}{text}</a> }).collect_view()}
            {more.is_some().then(|| view! { <button type="button" aria-controls="more-pages" aria-expanded=move || menu.get().to_string() class:here=move || menu.get() || ids.contains(&page.get().as_str()) on:click=move |_| menu.update(|m| *m = !*m)>{drawing("more")}{pick("More", "Mehr", "Altro")}</button> })}
        </nav>
        {more.map(|list| view! {
            <div class="more-pages" id="more-pages" class:shown=menu>
                <button type="button" class="scrim" tabindex="-1" aria-label=pick("Close", "Schliessen", "Chiudi") on:click=move |_| menu.set(false)></button>
                <nav aria-label=pick("More", "Mehr", "Altro")>{list.into_iter().map(|(id, text)| view! { <a href=router::to(id, "") aria-current=move || (page.get() == id).then_some("page")>{text}</a> }).collect_view()}</nav>
            </div>
        })}
    }.into_any()
}

#[component]
fn App() -> impl IntoView {
    let route = router::watch();
    let menu = RwSignal::new(false);
    let page = Memo::new(move |_| route.get().page);
    window_event_listener(leptos::ev::keydown, move |e| {
        if e.key() == "Escape" && menu.get_untracked() {
            menu.set(false);
            focus(".tabbar button");
        }
    });
    Effect::new(move |_| {
        let l = lang_signal().get();
        if let Some(r) = document().document_element() {
            let _ = r.set_attribute("lang", code(l));
        }
        let r = route.get();
        menu.set(false);
        // On a phone the row of competitions is wider than the screen.
        request_animation_frame(|| {
            let here = document().query_selector("body>.leagues [aria-current]").ok().flatten().and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok());
            if let Some((here, row)) = here.and_then(|h| { let row = h.parent_element()?; Some((h, row)) }) {
                row.set_scroll_left(here.offset_left() + here.offset_width() - row.client_width());
            }
        });
        let arg = r.args.first().map_or("", String::as_str);
        let game = || data::ready().then(|| data::game(arg)).flatten().map(|m| format!("{} \u{2013} {}", data::name(&m.home), data::name(&m.away)));
        let fixed = || match r.page.as_str() {
            "method" => Some(pick("Method", "Methode", "Metodo").to_string()),
            "duel" => Some(pick("Player against opponent", "Spieler gegen Gegner", "Giocatore contro avversario").to_string()),
            _ => None,
        };
        if let Some(c) = data::cup() {
            let club = |id: &String| data::name(id);
            let entry = c.clubs.iter().find(|x| x.slug == arg).map(|x| club(&x.id)).or_else(|| c.games.iter().find(|g| g.slug == arg).map(|g| format!("{} \u{2013} {}", club(&g.home), club(&g.away))));
            let title = nav().into_iter().find(|n| n.0 == r.page).map(|n| n.1.to_string()).or(entry).or_else(fixed);
            return document().set_title(&title.map_or("Champions League | Calciometro".into(), |t| format!("{t} | Champions League | Calciometro")));
        }
        if !data::ready() {
            return document().set_title("Calciometro");
        }
        let title = nav().into_iter().find(|n| n.0 == r.page).map(|n| n.1.to_string()).or_else(fixed).or_else(game).or_else(|| data::team(arg).map(|_| data::name(arg))).or_else(|| data::player(arg).map(|p| p.name.clone()));
        let league = data::rules().name;
        document().set_title(&title.map_or(format!("{league} | Calciometro"), |t| format!("{t} | {league} | Calciometro")));
    });
    move || {
        let l = lang_signal().get();
        let links = nav();
        let menu_there = !links.is_empty();
        view! {
            <a class="skip" href="#main" on:click=move |e| { e.prevent_default(); if let Some(h) = document().query_selector("h1").ok().flatten().and_then(|h| h.dyn_into::<web_sys::HtmlElement>().ok()) { let _ = h.focus(); } }>{pick("Skip to content", "Zum Inhalt", "Vai al contenuto")}</a>
            <nav class="leagues" class:dark=move || over(&page.get()) aria-label=pick("Competitions", "Wettbewerbe", "Competizioni")><div class="wrap">
                {router::leagues().map(|(id, name)| {
                    let here = router::here() == id;
                    view! { <a href=move || if here { router::to("home", "") } else { router::sibling(&page.get(), id) } aria-current=here.then_some("true")>{name}</a> }
                }).collect_view()}
            </div></nav>
            <header class="site" class:over=move || over(&page.get())>
                <div class="wrap">
                    <a class="brand" href=router::at("", "home", "")><img src="./favicon.svg" alt="" width="26" height="26"/>"Calciometro"</a>
                    {menu_there.then(|| view! {
<nav id="menu" aria-label=pick("Main", "Hauptmenü", "Menu principale")>{links.into_iter().map(|(id, text)| view! { <a href=router::to(id, "") aria-current=move || (page.get() == id).then_some("page")>{text}</a> }).collect_view()}</nav> })}
                    <search::Search/>
                    <select class="lang" aria-label=pick("Language", "Sprache", "Lingua") on:change=move |e| { set_lang(&event_target_value(&e)); set_timeout(|| focus(".lang"), std::time::Duration::ZERO); }>
                        {LANGUAGES.map(|(x, c, n)| view! { <option value=c lang=c selected=x == l>{n}</option> }).collect_view()}
                    </select>
                    <Theme/>
                </div>
            </header>
            <live::LiveBar/>
            <main id="main">{move || {
                let r = route.get();
                let arg = |i: usize| r.args.get(i).cloned().unwrap_or_default();
                match r.page.as_str() {
                    page if data::cup().is_some() => pages::cup_page(page, &arg(0)),
                    "overview" => view! { <pages::Overview/> }.into_any(),
                    "home" => view! { <pages::Home/> }.into_any(),
                    "matches" => view! { <pages::Matches/> }.into_any(),
                    "season" => view! { <pages::SeasonPage/> }.into_any(),
                    "forecast" => view! { <pages::ForecastPage tab=arg(0)/> }.into_any(),
                    "players" => view! { <pages::Players/> }.into_any(),
                    "player" => view! { <pages::Person id=arg(0)/> }.into_any(),
                    "team" => view! { <pages::TeamPage id=arg(0)/> }.into_any(),
                    "match" => view! { <pages::GamePage id=arg(0)/> }.into_any(),
                    "duel" => view! { <pages::Duel args=r.args.clone()/> }.into_any(),
                    "transfers" if has("transfers") => view! { <pages::Transfers/> }.into_any(),
                    "moments" if has("moments") => view! { <pages::Moments/> }.into_any(),
                    "method" => view! { <pages::Method/> }.into_any(),
                    _ => view! { <pages::Missing/> }.into_any(),
                }
            }}</main>
            <footer><div class="wrap">
                <p>{data::cup().map(|_| view! { <a href=router::to("method", "")>{pick("Method and sources", "Methode und Quellen", "Metodo e fonti")}</a> })}{data::ready().then(|| view! { <a href=router::to("duel", "")>{pick("Player against opponent", "Spieler gegen Gegner", "Giocatore contro avversario")}</a><a href=router::to("method", "")>{pick("Method and sources", "Methode und Quellen", "Metodo e fonti")}</a> })}<a href=router::privacy()>{pick("Privacy and contact", "Datenschutz und Kontakt", "Privacy e contatti")}</a><a href="https://github.com/flafliflo/serie-a-reality-check" target="_blank" rel="noopener">"GitHub"</a><a data-file href=format!("{}{}/feed.xml", model::address::BASE, code(lang()))>"RSS"</a></p>
                <p>{updated().map(|u| view! { <strong>{u}</strong>" " })}{origin()}</p>
            </div></footer>
            <TabBar page=page menu=menu/>
            <parts::TipLayer/>
        }
    }
}

fn main() {
    console_error_panic_hook::set_once();
    wasm_bindgen_futures::spawn_local(async {
        // First of all: it also takes its mark off the address.
        let arrival = arrival::prepare();
        let old = router::old();
        // An unknown competition gets the front page's data and says that nothing is there.
        let league = if old.is_some() { "serie-a".into() } else { router::place().league };
        let league = router::leagues().find(|l| l.0 == league).map_or("", |l| l.0);
        let ready = match fetch(league, "season").await {
            Ok(text) if league.is_empty() => data::load_glances(&text),
            Ok(text) if league == model::cup::ID => data::load_cup(&text),
            Ok(text) => data::load(&text),
            Err(e) => Err(format!("{e:?}")),
        };
        if let Some(b) = document().get_element_by_id("boot") {
            if let Err(e) = &ready {
                arrival::finish();
                leptos::logging::error!("{e}");
                // The text of the page stays below the message.
                b.set_class_name("failed");
                b.set_text_content(Some(match lang() {
                    i18n::Lang::De => "Die Daten konnten nicht geladen werden. Lade die Seite neu.",
                    i18n::Lang::En => "The data could not be loaded. Reload the page.",
                    i18n::Lang::It => "Impossibile caricare i dati. Ricarica la pagina.",
                }));
                return;
            }
            b.remove();
        }
        // The page as the builder wrote it.
        if let Some(t) = document().get_element_by_id("text") {
            if t.query_selector(".orb").ok().flatten().is_some() { pages::balls_seen(); }
            t.remove();
        }
        match old {
            Some(parts) => router::move_old(&parts),
            None if router::place().lang.is_none() => router::translate(),
            None => {}
        }
        leptos::mount::mount_to_body(App);
        router::resume();
        if let Some(arrival) = arrival {
            arrival.mount();
        }
        // Only the Serie A is watched live.
        if league == "serie-a" {
            live::start();
        }
    });
}
