//! The flight to a famous ground as a finished film. Grounds without one use the live drawing in `flight`.
use crate::i18n::pick;
use leptos::{html::Video, prelude::*};
use std::{ops::Range, time::Duration};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{JsFuture, spawn_local};

pub struct Film {
    /// The home club, and the files in `web/films`: `<id>-1080.mp4`, `<id>-720.mp4` and `<id>.webp`, the last picture.
    pub id: &'static str,
    /// Share of the film during which the name of the ground is shown.
    pub name: Range<f64>,
    /// Who measured the ground and its surroundings, with the address and the licence if it has to be named.
    source: (&'static str, &'static str),
    licence: Option<(&'static str, &'static str)>,
    /// Whether the files are there. Until then the live drawing is shown.
    pub(crate) ready: bool,
}
const CC_BY: (&str, &str) = ("CC BY 4.0", "https://creativecommons.org/licenses/by/4.0/");
pub(crate) const FILMS: [Film; 5] = [
    Film { id: "BVB", name: 0.42..0.6, source: ("Geobasis NRW", "https://www.wms.nrw.de/geobasis/wms_nw_dop"), licence: None, ready: true },
    Film {
        id: "FCB",
        name: 0.42..0.6,
        source: ("Bayerische Vermessungsverwaltung – www.geodaten.bayern.de", "https://www.geodaten.bayern.de"),
        licence: Some(CC_BY),
        ready: true,
    },
    Film {
        id: "MIL",
        name: 0.42..0.6,
        source: ("Overture Maps, © OpenStreetMap contributors", "https://www.openstreetmap.org/copyright"),
        licence: Some(("ODbL", "https://opendatacommons.org/licenses/odbl/")),
        ready: true,
    },
    Film {
        id: "JUV",
        name: 0.42..0.6,
        source: ("Overture Maps, © OpenStreetMap contributors", "https://www.openstreetmap.org/copyright"),
        licence: Some(("ODbL", "https://opendatacommons.org/licenses/odbl/")),
        ready: true,
    },
    Film {
        id: "LIV",
        name: 0.42..0.6,
        source: ("Overture Maps, © OpenStreetMap contributors", "https://www.openstreetmap.org/copyright"),
        licence: Some(("ODbL", "https://opendatacommons.org/licenses/odbl/")),
        ready: true,
    },
];

pub fn film(home: &str) -> Option<&'static Film> {
    FILMS.iter().find(|f| f.ready && f.id == home)
}

/// A slow connection gets the live page back instead of a waiting visitor.
const PATIENCE: Duration = Duration::from_secs(8);

/// Loads and plays as soon as it is on the page, and stays on its last picture.
#[component]
pub fn Approach(film: &'static Film, done: Callback<bool>, progress: RwSignal<f64>) -> impl IntoView {
    let node = NodeRef::<Video>::new();
    let over = StoredValue::new(false);
    let finish = move |landed: bool| {
        if over.try_get_value() == Some(false) {
            over.set_value(true);
            done.run(landed);
        }
    };
    let timer = set_timeout_with_handle(
        move || {
            if progress.try_get_untracked() == Some(0.) {
                finish(false)
            }
        },
        PATIENCE,
    )
    .ok();
    on_cleanup(move || {
        over.set_value(true);
        if let Some(t) = timer {
            t.clear()
        }
    });
    Effect::new(move |_| {
        let Some(video) = node.get() else { return };
        video.set_muted(true);
        // Telephones in power saving mode refuse to play. Then the visitor goes straight on.
        match video.play() {
            Ok(started) => spawn_local(async move {
                if JsFuture::from(started).await.is_err() {
                    finish(false)
                }
            }),
            Err(_) => finish(false),
        }
    });
    let wide = window().match_media("(min-width: 1000px)").ok().flatten().is_some_and(|m| m.matches());
    let src = format!("./films/{}-{}.mp4", film.id, if wide { 1080 } else { 720 });
    view! {
        <video node_ref=node src=src muted playsinline preload="auto" aria-hidden="true" tabindex="-1" disablepictureinpicture
            on:timeupdate=move |e| {
                let v: web_sys::HtmlVideoElement = event_target(&e);
                if v.duration() > 0. && !over.get_value() {
                    progress.set((v.current_time() / v.duration()).min(1.));
                }
            }
            on:ended=move |_| finish(true)
            on:error=move |_| finish(false)></video>
    }
}

/// Stops the film when the visitor skips it.
pub fn stop() {
    if let Some(v) = document().query_selector(".flight-film video").ok().flatten().and_then(|v| v.dyn_into::<web_sys::HtmlVideoElement>().ok()) {
        let _ = v.pause();
    }
}

/// Whose pictures and measurements the films are made of.
#[component]
pub fn FilmCredits(film: &'static Film) -> impl IntoView {
    let (who, page) = film.source;
    view! {
        <p>
            {pick("The film is our own 3D work on open data: ", "Der Film ist unsere eigene 3D-Arbeit aus offenen Daten: ", "Il filmato è un nostro lavoro 3D su dati aperti: ")}
            <a href=page>{who}</a>
            {film.licence.map(|(name, page)| view! { " ("<a href=page>{name}</a>")" })}", "
            <a href="https://cloudless.eox.at">"EOxCloudless"</a>" by EOX IT Services GmbH (contains modified Copernicus Sentinel data 2016, "
            <a href=CC_BY.1>{CC_BY.0}</a>"), NASA Blue Marble, NASA Black Marble."
        </p>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Without a name the match page does not offer the flight.
    #[test]
    fn every_film_belongs_to_a_named_ground() {
        for f in &FILMS {
            assert!(!crate::flight::venue(f.id).1.is_empty(), "{} has no name", f.id);
        }
    }
    #[test]
    fn every_film_has_its_files() {
        for f in FILMS.iter().filter(|f| f.ready) {
            for (end, most) in [("-1080.mp4", 11_500_000), ("-720.mp4", 4_500_000), (".webp", 400_000)] {
                let path = format!("{}/../../web/films/{}{end}", env!("CARGO_MANIFEST_DIR"), f.id);
                let size = std::fs::metadata(&path).unwrap_or_else(|_| panic!("{path}")).len();
                assert!(size > 10_000 && size < most, "{path} has {size} bytes");
            }
        }
    }
}
