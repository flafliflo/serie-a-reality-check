//! Pages live behind `#/page/argument`, so the site needs no server.
use crate::browser::transition;
use leptos::prelude::*;
use std::cell::Cell;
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
    let listener = window_event_listener_untyped("hashchange", move |_| {
        let next = current();
        if route.get_untracked() == next {
            return;
        }
        transition(move || {
            route.set(next);
            window().scroll_to_with_x_and_y(0., 0.);
            // Screen readers start at the new heading.
            set_timeout(
                || {
                    if let Some(h) = document().query_selector("h1").ok().flatten().and_then(|h| h.dyn_into::<web_sys::HtmlElement>().ok()) {
                        let _ = h.focus();
                        window().scroll_to_with_x_and_y(0., 0.);
                    }
                },
                std::time::Duration::ZERO,
            );
        });
    });
    on_cleanup(move || listener.remove());
    route
}
