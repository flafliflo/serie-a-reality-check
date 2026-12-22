//! Calciometro: the website, running entirely in the browser.
mod analysis;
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
mod pages;
mod parts;
mod replay;
mod router;
mod scene;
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

/// Loads one of the documents named in `index.html`.
pub async fn fetch(what: &str) -> Result<String, JsValue> {
    let url = js_sys::Reflect::get(&window(), &what.into())?.as_string().ok_or("no address")?;
    let response: web_sys::Response = JsFuture::from(window().fetch_with_str(&url)).await?.dyn_into()?;
    if !response.ok() {
        return Err(response.status().into());
    }
    JsFuture::from(response.text()?).await?.as_string().ok_or_else(|| "no text".into())
}

fn nav() -> [(&'static str, &'static str); 6] {
    [
        ("season", pick("Season", "Saison", "Stagione")),
        ("matches", pick("Games", "Spiele", "Partite")),
        ("forecast", pick("Forecast", "Prognose", "Previsione")),
        ("players", pick("Players", "Spieler", "Giocatori")),
        ("transfers", pick("Transfers", "Transfers", "Mercato")),
        ("moments", pick("Moments", "Momente", "Momenti")),
    ]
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

#[component]
fn App() -> impl IntoView {
    let route = router::watch();
    let menu = RwSignal::new(false);
    let page = Memo::new(move |_| route.get().page);
    window_event_listener(leptos::ev::keydown, move |e| {
        if e.key() == "Escape" && menu.get_untracked() {
            menu.set(false);
            focus(".burger");
        }
    });
    Effect::new(move |_| {
        let l = lang_signal().get();
        if let Some(r) = document().document_element() {
            let _ = r.set_attribute("lang", code(l));
        }
        let r = route.get();
        menu.set(false);
        let arg = r.args.first().map_or("", String::as_str);
        let game = || data::game(arg).map(|m| format!("{} \u{2013} {}", data::name(&m.home), data::name(&m.away)));
        let fixed = || match r.page.as_str() {
            "method" => Some(pick("Method", "Methode", "Metodo").to_string()),
            "duel" => Some(pick("Player against opponent", "Spieler gegen Gegner", "Giocatore contro avversario").to_string()),
            _ => None,
        };
        let title = nav().into_iter().find(|n| n.0 == r.page).map(|n| n.1.to_string()).or_else(fixed).or_else(game).or_else(|| data::team(arg).map(|t| t.name.clone())).or_else(|| data::player(arg).map(|p| p.name.clone()));
        document().set_title(&title.map_or("Calciometro: Serie A".into(), |t| format!("{t} | Calciometro")));
    });
    move || {
        let l = lang_signal().get();
        let season = data::site().season.replace('-', "/");
        view! {
            <a class="skip" href="#main" on:click=move |e| { e.prevent_default(); if let Some(h) = document().query_selector("h1").ok().flatten().and_then(|h| h.dyn_into::<web_sys::HtmlElement>().ok()) { let _ = h.focus(); } }>{pick("Skip to content", "Zum Inhalt", "Vai al contenuto")}</a>
            <header class="site" class:open=menu class:over=move || matches!(page.get().as_str(), "home" | "moments" | "matches")>
                <div class="wrap">
                    <a class="brand" href=crate::router::to("home", "")><img src="./favicon.svg" alt="" width="26" height="26"/>"Calciometro"</a>
                    // Before the menu for the keyboard, still last on screen.
                    <button type="button" class="burger" style="order:1" aria-controls="menu" aria-expanded=move || menu.get().to_string() aria-label=pick("Menu", "Menü", "Menu") on:click=move |_| menu.update(|m| *m = !*m)><i></i><i></i></button>
                    <nav id="menu" aria-label=pick("Main", "Hauptmenü", "Menu principale")>{nav().map(|(id, text)| view! { <a href=format!("#/{id}") aria-current=move || (page.get() == id).then_some("page")>{text}</a> }).collect_view()}</nav>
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
                    "home" => view! { <pages::Home/> }.into_any(),
                    "matches" => view! { <pages::Matches/> }.into_any(),
                    "season" => view! { <pages::SeasonPage/> }.into_any(),
                    "forecast" => view! { <pages::ForecastPage tab=arg(0)/> }.into_any(),
                    "players" => view! { <pages::Players/> }.into_any(),
                    "player" => view! { <pages::Person id=arg(0)/> }.into_any(),
                    "team" => view! { <pages::TeamPage id=arg(0)/> }.into_any(),
                    "match" => view! { <pages::GamePage id=arg(0)/> }.into_any(),
                    "duel" => view! { <pages::Duel args=r.args.clone()/> }.into_any(),
                    "transfers" => view! { <pages::Transfers/> }.into_any(),
                    "moments" => view! { <pages::Moments/> }.into_any(),
                    "method" => view! { <pages::Method/> }.into_any(),
                    _ => view! { <pages::Missing/> }.into_any(),
                }
            }}</main>
            <footer><div class="wrap">
                <p><a href=crate::router::to("duel", "")>{pick("Player against opponent", "Spieler gegen Gegner", "Giocatore contro avversario")}</a><a href=crate::router::to("method", "")>{pick("Method and sources", "Methode und Quellen", "Metodo e fonti")}</a><a href="https://github.com/flafliflo/serie-a-reality-check" target="_blank" rel="noopener">"GitHub"</a></p>
                <p>{t!("Season {season}. Estimates, not betting advice. Data from Wikipedia (CC BY-SA 4.0), openfootball and Highlightly. An independent fan project without ties to Lega Serie A or any club.", "Saison {season}. Schätzungen, keine Wetttipps. Daten von Wikipedia (CC BY-SA 4.0), openfootball und Highlightly. Ein unabhängiges Fanprojekt ohne Verbindung zur Lega Serie A oder zu einem Klub.", "Stagione {season}. Stime, non consigli sulle scommesse. Dati da Wikipedia (CC BY-SA 4.0), openfootball e Highlightly. Progetto indipendente di un tifoso, non legato alla Lega Serie A né ad alcun club.")}</p>
            </div></footer>
            <parts::TipLayer/>
        }
    }
}

fn main() {
    console_error_panic_hook::set_once();
    wasm_bindgen_futures::spawn_local(async {
        let ready = match fetch("season").await {
            Ok(text) => data::load(&text),
            Err(e) => Err(format!("{e:?}")),
        };
        if let Some(b) = document().get_element_by_id("boot") {
            if let Err(e) = &ready {
                leptos::logging::error!("{e}");
                b.set_text_content(Some(match lang() {
                    i18n::Lang::De => "Die Daten konnten nicht geladen werden. Lade die Seite neu.",
                    i18n::Lang::En => "The data could not be loaded. Reload the page.",
                    i18n::Lang::It => "Impossibile caricare i dati. Ricarica la pagina.",
                }));
                return;
            }
            b.remove();
        }
        leptos::mount::mount_to_body(App);
        live::start();
    });
}
