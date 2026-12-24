//! Carries one crest ring across a full-document league navigation.
use crate::{browser, router};
use leptos::prelude::*;
use serde::Deserialize;
use std::time::Duration;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement, HtmlImageElement};

#[derive(Deserialize)]
pub struct Arrival {
    league: String,
    time: f64,
    crests: Vec<String>,
}

impl Arrival {
    fn fresh(&self, league: &str, now: f64) -> bool {
        self.league == league && (0.0..8000.0).contains(&(now - self.time))
    }
}

fn elements(root: &Element, selector: &str) -> Vec<HtmlElement> {
    let Ok(list) = root.query_selector_all(selector) else { return vec![] };
    (0..list.length()).filter_map(|i| list.item(i)?.dyn_into().ok()).collect()
}

pub fn active() -> bool {
    document().document_element().is_some_and(|html| html.has_attribute("data-arriving"))
}

pub fn finish() {
    if let Some(ring) = document().get_element_by_id("crest-arrival") { ring.remove(); }
    if let Some(html) = document().document_element() {
        for crest in elements(&html, "[data-crest-flight]") {
            let _ = crest.remove_attribute("data-crest-flight");
            for key in ["--dx", "--dy", "--mx", "--my", "--scale", "--delay"] {
                let _ = crest.style().remove_property(key);
            }
            if crest.get_attribute("style").as_deref() == Some("") { let _ = crest.remove_attribute("style"); }
        }
        let _ = html.remove_attribute("data-landing");
        let _ = html.remove_attribute("data-arriving");
        if let Some(el) = html.dyn_ref::<HtmlElement>() { let _ = el.style().remove_property("--last-crest"); }
    }
}

/// index.html draws the ring at once, before this program has loaded. Here it is taken over, or removed if it does not belong here.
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
    if kind != "navigate" || route.page != "home" || browser::calm() || w.scroll_y().ok()? > 1.
        || !entry.fresh(&route.league, js_sys::Date::now()) || entry.crests.is_empty() || entry.crests.len() > 36 {
        return None;
    }
    let doc = document();
    doc.get_element_by_id("crest-arrival")?;
    doc.document_element()?.set_attribute("data-arriving", "").ok()?;
    window_event_listener(leptos::ev::pagehide, |_| finish());
    let left = (8000. - (js_sys::Date::now() - entry.time)).max(0.) as u64;
    set_timeout(move || {
        if document().get_element_by_id("boot").is_some() { finish(); }
    }, Duration::from_millis(left));
    Some(entry)
}

impl Arrival {
    pub fn mount(self) {
        let drawn = browser::now_ms();
        request_animation_frame(move || self.wait(drawn));
    }

    fn wait(self, drawn: f64) {
        let Some(ring) = document().get_element_by_id("crest-arrival") else { return };
        let route = router::place();
        if browser::calm() || window().scroll_y().unwrap_or(0.) > 1. || route.page != "home"
            || !self.fresh(&route.league, js_sys::Date::now()) { return finish(); }
        let Some(row) = document().query_selector(".hero .order, .cup-top .podium").ok().flatten() else { return finish() };
        ring.set_class_name("crest-ring landing dark");
        let waiting = elements(&row, ".crest img").iter().any(|el| el.dyn_ref::<HtmlImageElement>().is_some_and(|img| !img.complete()));
        if waiting && browser::now_ms() - drawn < 300. {
            request_animation_frame(move || self.wait(drawn));
        } else {
            self.land(&row, &ring);
        }
    }

    fn land(&self, row: &Element, ring: &Element) {
        let targets = elements(row, ".crest");
        if targets.is_empty() { return finish(); }
        let badges = elements(ring, ".crest");
        let viewport = document().document_element().unwrap();
        let width = f64::from(viewport.client_width());
        let mut used = vec![false; badges.len()];
        let rects: Vec<_> = badges.iter().map(|b| b.get_bounding_client_rect()).collect();
        for (i, target) in targets.iter().enumerate() {
            let src = target.query_selector("img").ok().flatten().and_then(|img| img.get_attribute("src"));
            let slot = src.and_then(|src| self.crests.iter().position(|f| f == &src)).unwrap_or(i % badges.len());
            let from = &rects[slot];
            let to = target.get_bounding_client_rect();
            let x = to.x() + to.width() / 2.;
            let dx = from.x() + from.width() / 2. - x;
            let dy = from.y() + from.height() / 2. - to.y() - to.height() / 2.;
            let margin = (from.width().max(to.width()) / 2.).min(width / 2.);
            let mx = (x + dx * 0.42 - dy * 0.08).clamp(margin, width - margin) - x;
            let style = target.style();
            for (key, v) in [("--dx", dx), ("--dy", dy), ("--mx", mx), ("--my", dy * 0.42 + dx * 0.08)] {
                let _ = style.set_property(key, &format!("{v}px"));
            }
            let _ = style.set_property("--scale", &(from.width() / to.width().min(to.height()).max(1.)).to_string());
            let _ = style.set_property("--delay", &format!("{}ms", i * 24));
            let _ = target.set_attribute("data-crest-flight", "");
            used[slot] = true;
        }
        for (i, badge) in badges.iter().enumerate() {
            if used[i] { badge.remove(); continue; }
            let from = &rects[i];
            let to = targets[i % targets.len()].get_bounding_client_rect();
            let dx = to.x() + to.width() / 2. - from.x() - from.width() / 2.;
            let dy = to.y() + to.height() / 2. - from.y() - from.height() / 2.;
            let _ = badge.style().set_property("--dx", &format!("{dx}px"));
            let _ = badge.style().set_property("--dy", &format!("{dy}px"));
            let _ = badge.style().set_property("--delay", &format!("{}ms", i * 24));
            let _ = badge.set_attribute("data-extra", "");
        }
        let last = 720 + 24 * (targets.len().max(badges.len()) - 1);
        let _ = viewport.unchecked_ref::<HtmlElement>().style().set_property("--last-crest", &format!("{last}ms"));
        let _ = viewport.set_attribute("data-landing", "");
        set_timeout(finish, Duration::from_millis(last as u64 + 120));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrival_is_for_this_league_and_less_than_eight_seconds_old() {
        let entry = Arrival { league: "serie-a".into(), time: 1000., crests: vec![] };
        assert!(entry.fresh("serie-a", 1000.) && entry.fresh("serie-a", 8999.));
        assert!(!entry.fresh("premier-league", 1000.));
        assert!(!entry.fresh("serie-a", 999.) && !entry.fresh("serie-a", 9000.));
    }
}
