//! Takes over from the first screen that the front page has already drawn: index.html shows it again at once
//! as `#crest-stage`, and it fades when the real page lies in the same place underneath.
use crate::{browser, router};
use leptos::prelude::*;
use serde::Deserialize;
use std::time::Duration;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlImageElement};

#[derive(Deserialize)]
pub struct Arrival {
    league: String,
    time: f64,
}

impl Arrival {
    fn fresh(&self, league: &str, now: f64) -> bool {
        self.league == league && (0.0..8000.0).contains(&(now - self.time))
    }
}

fn stage() -> Option<Element> {
    document().get_element_by_id("crest-stage")
}

pub fn active() -> bool {
    stage().is_some()
}

pub fn finish() {
    if let Some(stage) = stage() { stage.remove(); }
}

/// Before the league data are fetched. Whatever does not belong here is removed.
pub fn prepare() -> Option<Arrival> {
    let arrival = take();
    if arrival.is_none() { finish(); }
    arrival
}

fn take() -> Option<Arrival> {
    let w = window();
    let storage = w.session_storage().ok()??;
    let raw = storage.get_item("crest-arrival").ok().flatten();
    let _ = storage.remove_item("crest-arrival");
    if w.location().hash().ok()?.as_str() != "#boot" { return None; }
    let history = w.history().ok()?;
    let url = w.location().pathname().ok()? + &w.location().search().ok()?;
    let _ = history.replace_state_with_url(&history.state().ok()?, "", Some(&url));
    let entry: Arrival = serde_json::from_str(&raw?).ok()?;
    let route = router::place();
    let nav = w.performance()?.get_entries_by_type("navigation").get(0);
    let kind = js_sys::Reflect::get(&nav, &"type".into()).ok()?.as_string()?;
    if kind != "navigate" || route.page != "home" || browser::calm() || !entry.fresh(&route.league, js_sys::Date::now()) { return None; }
    stage()?;
    window_event_listener(leptos::ev::pagehide, |_| finish());
    Some(entry)
}

impl Arrival {
    pub fn mount(self) {
        let drawn = browser::now_ms();
        request_animation_frame(move || self.wait(drawn));
    }

    /// The crests of the real page must be there before the picture goes.
    fn wait(self, drawn: f64) {
        let Some(stage) = stage() else { return };
        let list = document().query_selector_all("#main :is(.order,.cup-top .podium) .crest img").ok();
        let ready = list.is_some_and(|l| (0..l.length()).all(|i| l.item(i).and_then(|n| n.dyn_into::<HtmlImageElement>().ok()).is_some_and(|img| {
            let _ = img.set_attribute("loading", "eager");
            img.complete()
        })));
        if !ready && browser::now_ms() - drawn < 600. {
            request_animation_frame(move || self.wait(drawn));
        } else {
            let _ = stage.class_list().add_1("done");
            set_timeout(finish, Duration::from_millis(260));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrival_is_for_this_league_and_less_than_eight_seconds_old() {
        let entry = Arrival { league: "serie-a".into(), time: 1000. };
        assert!(entry.fresh("serie-a", 1000.) && entry.fresh("serie-a", 8999.));
        assert!(!entry.fresh("premier-league", 1000.));
        assert!(!entry.fresh("serie-a", 999.) && !entry.fresh("serie-a", 9000.));
    }
}
