//! Real addresses. The builder writes a file for each of them; inside one competition the app changes the page itself.
use crate::browser::transition;
use crate::data::{ready, slugs};
use crate::i18n::lang;
use leptos::prelude::*;
use model::address::{self, BASE, ORIGIN, Place};
use model::rules;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap};
use wasm_bindgen::{JsCast, JsValue};

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Route {
    pub page: String,
    /// Ids of the data, not the names in the address.
    pub args: Vec<String>,
}

fn decode(s: &str) -> String {
    js_sys::decode_uri_component(s).map_or_else(|_| s.into(), String::from)
}

/// The address as it stands in the address bar. Usable before the data is there.
pub fn place() -> Place {
    address::read(&decode(&window().location().pathname().unwrap_or_default()))
}

/// The competition whose data is loaded, empty on the front page.
fn league() -> &'static str {
    if ready() { crate::data::rules().id } else if crate::data::cup().is_some() { model::cup::ID } else { "" }
}

/// Address of a page of any competition. `rest` is written as in addresses.
pub fn at(league: &str, page: &str, rest: &str) -> String {
    address::path(lang() as usize, league, page, &[rest])
}

/// Address of a page of this competition. The forecast keeps its view after a question mark.
pub fn to(page: &str, entry: &str) -> String {
    match (page, entry) {
        ("forecast", view) if !view.is_empty() && view != "table" => format!("{}?{view}", at(league(), page, "")),
        ("forecast", _) => at(league(), page, ""),
        _ => at(league(), page, entry),
    }
}

/// Where the site says what it stores and who writes it. The front page borrows the page of the first league.
pub fn privacy() -> String {
    let league = if league().is_empty() { "serie-a" } else { league() };
    format!("{}?privacy", at(league, "method", ""))
}

/// The part of a page its address asks for. Opens it and goes there.
fn show_part() -> bool {
    let route = current();
    if route.page != "method" || route.args.first().is_none_or(|a| a != "privacy") {
        return false;
    }
    let Some(part) = document().get_element_by_id("privacy") else { return false };
    let _ = part.set_attribute("open", "");
    part.scroll_into_view();
    if let Some(title) = part.query_selector("summary").ok().flatten().and_then(|t| t.dyn_into::<web_sys::HtmlElement>().ok()) {
        let _ = title.focus();
    }
    true
}

/// Address of a club, player or game, by its id.
pub fn href(page: &str, id: &str) -> String {
    let name = slugs().map_or(id, |s| s.of(id));
    if page == "duel" { format!("{}?{name}", to(page, "")) } else { to(page, name) }
}

pub fn duel(player: &str, opponent: &str, venue: &str) -> String {
    format!("{}/{}/{venue}", href("duel", player), slugs().map_or(opponent, |s| s.of(opponent)))
}

thread_local! {
    static ROUTE: Cell<Option<RwSignal<Route>>> = const { Cell::new(None) };
    /// Where the reader left each address.
    static LEFT: RefCell<HashMap<String, f64>> = RefCell::new(HashMap::new());
    /// The address on screen. When the browser goes back, its own has already changed.
    static SHOWN: RefCell<String> = const { RefCell::new(String::new()) };
}

fn address_bar() -> String {
    let l = window().location();
    l.pathname().unwrap_or_default() + &l.search().unwrap_or_default()
}

/// Reads an address with the names of the loaded competition.
fn resolve(place: Place, query: &str) -> Route {
    let Place { league: wanted, page, mut args, .. } = place;
    if wanted != league() {
        return Route { page: "missing".into(), args };
    }
    if wanted.is_empty() {
        return Route { page: "overview".into(), args: vec![] };
    }
    if matches!(page.as_str(), "duel" | "forecast" | "method") {
        args.extend(query.trim_start_matches('?').split('/').filter(|p| !p.is_empty()).map(String::from));
    }
    if let Some(s) = slugs() {
        if let Some(first) = args.first_mut() {
            *first = s.id(&page, first).into();
        }
        if page == "duel" && let Some(rival) = args.get_mut(1) {
            *rival = s.id("team", rival).into();
        }
    }
    Route { page, args }
}

fn current() -> Route {
    resolve(place(), &decode(&window().location().search().unwrap_or_default()))
}

fn write(url: &str, new: bool) {
    if let Ok(h) = window().history() {
        let _ = if new { h.push_state_with_url(&JsValue::NULL, "", Some(url)) } else { h.replace_state_with_url(&JsValue::NULL, "", Some(url)) };
    }
    SHOWN.set(address_bar());
    if let Ok(Some(feed)) = document().query_selector("link[type='application/rss+xml']") {
        let _ = feed.set_attribute("href", &format!("{ORIGIN}{BASE}{}/feed.xml", crate::i18n::code(lang())));
    }
    // Shared links and bookmarks use this address, so it follows the page.
    if let Some(link) = document().query_selector("link[rel=canonical]").ok().flatten() {
        let path = url.split('?').next().unwrap_or(url);
        let _ = link.set_attribute("href", &format!("{ORIGIN}{path}"));
    }
}

/// Puts an address in the address bar without drawing the page again.
pub fn replace(url: &str) {
    write(url, false);
    if let Some(route) = ROUTE.get() {
        route.update_untracked(|r| *r = current());
    }
}

/// The address of the shown page in the language of now.
pub fn translate() {
    let place = place();
    let rest: Vec<&str> = place.args.iter().map(String::as_str).collect();
    let page = if place.page == "missing" { "home" } else { &place.page };
    let query = window().location().search().unwrap_or_default();
    replace(&format!("{}{query}", address::path(lang() as usize, &place.league, page, &rest)));
}

/// Addresses of the first versions, `#/team/LAZ`, all belonged to the Serie A.
pub fn old() -> Option<Vec<String>> {
    let hash = window().location().hash().ok()?;
    let parts: Vec<String> = hash.strip_prefix("#/")?.split('/').filter(|p| !p.is_empty()).map(decode).collect();
    (place().league.is_empty() && !parts.is_empty()).then_some(parts)
}

/// Replaces such an address by the one of today.
pub fn move_old(parts: &[String]) {
    let part = |i: usize| parts.get(i).map_or("", String::as_str);
    let url = match (part(0), part(1)) {
        ("duel" | "matchup", player) if !player.is_empty() => if part(2).is_empty() { href("duel", player) } else { duel(player, part(2), if part(3) == "away" { "away" } else { "home" }) },
        ("matchup", _) => to("duel", ""),
        ("forecast", view) => to("forecast", view),
        (page, "") => to(page, ""),
        (page, id) => href(page, id),
    };
    write(&url, false);
}

/// Shows what the address bar says.
fn arrive(route: RwSignal<Route>, y: f64) {
    crate::parts::hide_tip();
    let next = current();
    if route.get_untracked() == next {
        if show_part() {
            return;
        }
        return window().scroll_to_with_x_and_y(0., y);
    }
    transition(move || {
        route.set(next);
        window().scroll_to_with_x_and_y(0., y);
        // Screen readers start at the new heading.
        set_timeout(
            move || {
                if y == 0. && show_part() {
                    return;
                }
                if let Some(h) = document().query_selector("h1").ok().flatten().and_then(|h| h.dyn_into::<web_sys::HtmlElement>().ok()) {
                    let _ = h.focus();
                    window().scroll_to_with_x_and_y(0., y);
                }
            },
            std::time::Duration::ZERO,
        );
    });
}

fn leave() {
    let y = window().scroll_y().unwrap_or(0.);
    LEFT.with_borrow_mut(|l| l.insert(SHOWN.with_borrow(Clone::clone), y));
}

/// Notes the place on the page in the browser's history, for coming back after the site was loaded anew.
fn note() {
    if let (Ok(h), Ok(y)) = (window().history(), window().scroll_y()) {
        let _ = h.replace_state(&y.into(), "");
    }
}

/// Goes back to the place noted in the history, once the page is drawn.
pub fn resume() {
    if let Some(y) = window().history().and_then(|h| h.state()).ok().and_then(|s| s.as_f64()) {
        return window().scroll_to_with_x_and_y(0., y);
    }
    show_part();
}

/// A link of this site under the pointer or the focus, and its address.
fn link(e: &web_sys::Event) -> Option<(web_sys::Element, String)> {
    let link = e.target()?.dyn_into::<web_sys::Element>().ok()?.closest("a[href]").ok().flatten()?;
    let url = link.get_attribute("href").filter(|u| u.starts_with(BASE) && !link.has_attribute("target") && !link.has_attribute("data-file"))?;
    Some((link, url))
}

fn plain(e: &web_sys::MouseEvent) -> bool {
    !(e.default_prevented() || e.button() != 0 || e.meta_key() || e.ctrl_key() || e.shift_key() || e.alt_key())
}

/// Whether this app can show the address itself: same competition, same language.
fn ours(url: &str) -> bool {
    let place = address::read(url.split('?').next().unwrap_or_default());
    place.lang == Some(lang() as usize) && place.league == league()
}

/// Shows at once that another competition is on its way, because its page is loaded anew.
fn depart(link: &web_sys::Element) {
    let Some(root) = document().document_element() else { return };
    let _ = root.set_attribute("data-leaving", "");
    if let Some(row) = link.closest(".leagues").ok().flatten() {
        if let Some(old) = row.query_selector("[aria-current]").ok().flatten() {
            let _ = old.remove_attribute("aria-current");
            let _ = old.set_attribute("data-here", "");
        }
        let _ = link.set_attribute("aria-current", "true");
    }
    set_timeout(stay, std::time::Duration::from_secs(12));
}

/// Undoes `depart` when the reader is still here or comes back.
fn stay() {
    let Some(root) = document().document_element().filter(|r| r.has_attribute("data-leaving")) else { return };
    let _ = root.remove_attribute("data-leaving");
    if let Some(old) = document().query_selector(".leagues [data-here]").ok().flatten() {
        if let Some(new) = document().query_selector(".leagues [aria-current]").ok().flatten() {
            let _ = new.remove_attribute("aria-current");
        }
        let _ = old.remove_attribute("data-here");
        let _ = old.set_attribute("aria-current", "true");
    }
}

/// Fetches the page and the numbers of another competition as soon as somebody aims at its link.
fn prepare(url: &str) {
    thread_local!(static ASKED: RefCell<BTreeSet<String>> = const { RefCell::new(BTreeSet::new()) });
    if ours(url) || crate::browser::saves_data() || !ASKED.with_borrow_mut(|a| a.insert(url.into())) {
        return;
    }
    if let (Ok(hint), Some(head)) = (document().create_element("link"), document().head()) {
        let _ = hint.set_attribute("rel", "prefetch");
        let _ = hint.set_attribute("href", url);
        let _ = head.append_child(&hint);
    }
    let next = address::read(url.split('?').next().unwrap_or_default()).league;
    leptos::task::spawn_local(async move {
        let _ = crate::fetch(&next, "season").await;
    });
}

pub fn watch() -> RwSignal<Route> {
    let route = RwSignal::new(current());
    ROUTE.set(Some(route));
    SHOWN.set(address_bar());
    // Places on the page are kept here, because the page is drawn after the browser would restore them.
    if let Ok(h) = window().history() {
        let _ = h.set_scroll_restoration(web_sys::ScrollRestoration::Manual);
    }
    let clicks = window_event_listener(leptos::ev::click, move |e| {
        match link(&e).filter(|_| plain(&e)) {
            Some((_, url)) if ours(&url) => {
                e.prevent_default();
                leave();
                write(&url, url != address_bar());
                arrive(route, 0.);
            }
            Some((link, _)) => {
                note();
                depart(&link);
            }
            None => {}
        }
    });
    for aim in ["pointerover", "touchstart", "focusin"] {
        let aimed = window_event_listener_untyped(aim, |e| if let Some((_, url)) = link(&e) { prepare(&url) });
        on_cleanup(move || aimed.remove());
    }
    let hidden = window_event_listener_untyped("pagehide", |_| note());
    on_cleanup(move || hidden.remove());
    let shown = window_event_listener_untyped("pageshow", |_| stay());
    on_cleanup(move || shown.remove());
    on_cleanup(move || clicks.remove());
    let back = window_event_listener_untyped("popstate", move |_| {
        leave();
        let now = address_bar();
        let y = LEFT.with_borrow(|l| l.get(&now).copied()).unwrap_or(0.);
        // Going back over a change of language.
        if let Some(l) = place().lang.filter(|l| *l != lang() as usize) {
            crate::i18n::show(l);
        }
        write(&now, false);
        arrive(route, y);
    });
    on_cleanup(move || back.remove());
    route
}

/// The same kind of page in another competition, for the row above the menu.
pub fn sibling(page: &str, league: &str) -> String {
    let page = match page {
        "player" => "players",
        "match" => "matches",
        "team" => "season",
        // Not every competition has these.
        "transfers" | "moments" | "overview" | "missing" => "home",
        other => other,
    };
    let page = if league == model::cup::ID && matches!(page, "players" | "duel") { "home" } else { page };
    at(league, page, "")
}

/// Ids and names of the competitions in the order of the row.
pub fn leagues() -> impl Iterator<Item = (&'static str, &'static str)> {
    rules::LEAGUES.into_iter().map(|r| (r.id, r.name)).chain(model::cup::SHOWN.then_some((model::cup::ID, model::cup::NAME)))
}

/// The competition whose pages are open, empty on the front page.
pub fn here() -> &'static str {
    league()
}
