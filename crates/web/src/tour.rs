//! The short film after the landing: the stands, a landmark, the town from above. Photos with a moving camera.
use crate::i18n::pick;
use crate::t;
use leptos::prelude::*;
use model::types::Map;
use serde::Deserialize;
use std::{sync::LazyLock, time::Duration};

#[derive(Deserialize)]
pub struct Shot {
    file: String,
    /// A tower: the camera climbs it instead of moving sideways.
    #[serde(default)]
    tall: bool,
    /// What it shows, in English, German and Italian.
    name: [String; 3],
    by: String,
    licence: String,
    /// Title of the page at Wikimedia Commons.
    source: String,
}
static SHOTS: LazyLock<Map<Vec<Shot>>> = LazyLock::new(|| serde_json::from_str(include_str!("../../../data/tour.json")).expect("tour.json"));

/// The pictures for a home game. Clubs that share a ground have their own supporters in it.
pub fn shots(home: &str) -> &'static [Shot] {
    SHOTS.get(home).or_else(|| SHOTS.get(crate::flight::venue(home).0)).map_or(&[], Vec::as_slice)
}
fn title(s: &'static Shot) -> &'static str {
    pick(&s.name[0], &s.name[1], &s.name[2])
}
const SECONDS: f64 = 2.5;

/// Plays when told to. The first two pictures load at once, each later one while the two before it are shown.
#[component]
pub fn Tour(#[prop(into)] home: String, #[prop(into)] play: Signal<bool>, done: Callback<bool>) -> impl IntoView {
    let shots = shots(&home);
    let now = RwSignal::new(None::<usize>);
    let missing = RwSignal::new(Vec::<usize>::new());
    let timer = StoredValue::new(None::<TimeoutHandle>);
    let next = move || {
        let from = now.get_untracked().map_or(0, |i| i + 1);
        match (from..shots.len()).find(|i| !missing.with_untracked(|m| m.contains(i))) {
            Some(i) => now.set(Some(i)),
            None => done.run(true),
        }
    };
    Effect::new(move |_| {
        if play.get() && now.get_untracked().is_none() {
            next();
        }
    });
    Effect::new(move |_| {
        if now.get().is_some() {
            timer.set_value(set_timeout_with_handle(next, Duration::from_secs_f64(SECONDS)).ok());
        }
    });
    on_cleanup(move || {
        if let Some(t) = timer.try_get_value().flatten() {
            t.clear();
        }
    });
    view! {
        <div class="tour" class:playing=move || now.get().is_some()>
            {shots.iter().enumerate().map(|(i, s)| {
                let shown = move || now.get().is_some_and(|n| i == n || i + 1 == n);
                let near = Memo::new(move |was: Option<&bool>| was == Some(&true) || i <= now.get().map_or(1, |n| n + 2));
                view! {
                    <figure class:shown=shown class:tall=s.tall class:past=move || now.get().is_some_and(|n| i < n) style=format!("--way:{}", if i % 2 == 0 { 1 } else { -1 })>
                        <img src=move || near.get().then(|| format!("./tour/{}.webp", s.file)) alt="" decoding="async" on:error=move |_| missing.update(|m| m.push(i))/>
                        <figcaption><strong>{title(s)}</strong><small>{credit(s)}</small></figcaption>
                    </figure>
                }
            }).collect_view()}
        </div>
    }
}
fn credit(s: &'static Shot) -> String {
    let (by, licence) = (&s.by, &s.licence);
    t!("Photo: {by}, {licence}", "Foto: {by}, {licence}", "Foto: {by}, {licence}")
}
fn deed(licence: &str) -> Option<String> {
    let mut words = licence.split(' ');
    match (words.next(), words.next(), words.next()) {
        (Some("CC"), Some(kind), Some(version)) => {
            let country = words.next().map(|c| format!("{c}/")).unwrap_or_default();
            Some(format!("https://creativecommons.org/licenses/{}/{version}/{country}", kind.to_lowercase()))
        }
        _ => None,
    }
}

/// Who took the pictures, with links to the originals and their licences.
#[component]
pub fn TourCredits(#[prop(into)] home: String) -> impl IntoView {
    let shots = shots(&home);
    (!shots.is_empty()).then(|| {
        view! {
            <p>{pick("Photos from Wikimedia Commons, cropped: ", "Fotos von Wikimedia Commons, zugeschnitten: ", "Foto da Wikimedia Commons, ritagliate: ")}
            {shots.iter().enumerate().map(|(i, s)| view! {
                {(i > 0).then_some("; ")}
                <a href=format!("https://commons.wikimedia.org/wiki/{}", js_sys::encode_uri_component(&s.source))>{title(s)}</a>", "{s.by.clone()}", "
                {match deed(&s.licence) { Some(url) => view! { <a href=url>{s.licence.clone()}</a> }.into_any(), None => s.licence.clone().into_any() }}
            }).collect_view()}"."</p>
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_picture_is_there_and_credited() {
        for (ground, shots) in SHOTS.iter() {
            assert!((1..=4).contains(&shots.len()), "{ground}");
            for s in shots {
                let file = format!("{}/../../web/tour/{}.webp", env!("CARGO_MANIFEST_DIR"), s.file);
                assert!(std::path::Path::new(&file).exists(), "{file}");
                assert!(s.source.starts_with("File:") && !s.by.is_empty() && !s.licence.is_empty(), "{}", s.file);
                assert!(s.name.iter().all(|n| !n.is_empty()));
                assert!(deed(&s.licence).is_some() || ["CC0", "Public domain"].contains(&s.licence.as_str()), "{}", s.licence);
            }
        }
    }
}
