//! Pages live behind `#/page/argument`, so the site needs no server.
use crate::browser::transition;
use leptos::prelude::*;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use wasm_bindgen::JsCast;

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Route {
    pub page: String,
    pub args: Vec<String>,
}

fn decode(s: &str) -> String {
    js_sys::decode_uri_component(s).map_or_else(|_| s.into(), String::from)
}

fn parse(hash: &str) -> Route {
    let mut parts = hash.trim_start_matches(['#', '/']).split('/').filter(|p| !p.is_empty()).map(decode);
    let page = parts.next().unwrap_or_else(|| "home".into());
    // Addresses of the first version of this site.
    let page = match page.as_str() {
        "matchup" => "duel".into(),
        _ => page,
    };
    Route { page, args: parts.collect() }
}

pub fn href(page: &str, id: &str) -> String {
    format!("#/{page}/{}", String::from(js_sys::encode_uri_component(id)))
}

pub fn duel(player: &str, opponent: &str, venue: &str) -> String {
    format!("{}/{opponent}/{venue}", href("duel", player))
}

thread_local! {
    static ROUTE: Cell<Option<RwSignal<Route>>> = const { Cell::new(None) };
    /// Where the reader left each address, and whether the next change comes from a link.
    static LEFT: RefCell<HashMap<String, f64>> = RefCell::new(HashMap::new());
    static CLICKED: Cell<bool> = const { Cell::new(false) };
}

fn current() -> Route {
    parse(&window().location().hash().unwrap_or_default())
}

/// Puts an address in the address bar without drawing the page again.
pub fn replace(url: &str) {
    if let Ok(h) = window().history() {
        let _ = h.replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(url));
    }
    if let Some(route) = ROUTE.get() {
        route.update_untracked(|r| *r = current());
    }
}

pub fn watch() -> RwSignal<Route> {
    let route = RwSignal::new(current());
    ROUTE.set(Some(route));
    let clicks = window_event_listener_untyped("click", |e| {
        let link = e.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()).and_then(|t| t.closest("a[href^='#/']").ok().flatten());
        if link.is_some() {
            CLICKED.set(true);
            let y = window().scroll_y().unwrap_or(0.);
            LEFT.with_borrow_mut(|l| l.insert(window().location().hash().unwrap_or_default(), y));
        }
    });
    on_cleanup(move || clicks.remove());
    let listener = window_event_listener_untyped("hashchange", move |_| {
        let next = current();
        // A link starts at the top, going back returns to the old place.
        let y = if CLICKED.replace(false) { 0. } else { LEFT.with_borrow(|l| l.get(&window().location().hash().unwrap_or_default()).copied()).unwrap_or(0.) };
        if route.get_untracked() == next {
            return;
        }
        transition(move || {
            route.set(next);
            window().scroll_to_with_x_and_y(0., y);
            // Screen readers start at the new heading.
            set_timeout(
                move || {
                    if let Some(h) = document().query_selector("h1").ok().flatten().and_then(|h| h.dyn_into::<web_sys::HtmlElement>().ok()) {
                        let _ = h.focus();
                        window().scroll_to_with_x_and_y(0., y);
                    }
                },
                std::time::Duration::ZERO,
            );
        });
    });
    on_cleanup(move || listener.remove());
    route
}
