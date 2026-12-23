//! The opening of the front page: what the site is, the title chances, the prediction against the table and
//! the choice of competition. Everything stands here as text; `web/opening/opening.js` turns it into one journey.
use super::overview::{club, league};
use crate::browser::calm;
use crate::data::glances;
use crate::fmt::{day, num, percent, signed};
use crate::i18n::pick;
use crate::parts::{Crest, LOGOS};
use crate::router::at;
use crate::t;
use leptos::{html, prelude::*};
use model::site::{Glance, Place};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{JsFuture, spawn_local};

/// How many points the picture is made of. One stands for `draws / POINTS` simulated seasons.
const POINTS: u32 = 10_000;

/// Whether this browser can draw the journey and its reader wants movement.
fn able() -> bool {
    let canvas = document().create_element("canvas").ok().and_then(|c| c.dyn_into::<web_sys::HtmlCanvasElement>().ok());
    !calm() && canvas.is_some_and(|c| c.get_context("webgl2").is_ok_and(|g| g.is_some()))
}

/// Loads the script and starts it. Gives back the function that takes everything away again.
async fn start(root: web_sys::Element) -> Result<js_sys::Function, JsValue> {
    let file = crate::file("", "opening").ok_or("no script")?;
    let url = web_sys::Url::new_with_base(&file, &document().base_uri()?.unwrap_or_default())?.href();
    let load = js_sys::Function::new_with_args("url", "return import(url)");
    let module = JsFuture::from(load.call1(&JsValue::NULL, &url.into())?.dyn_into::<js_sys::Promise>()?).await?;
    js_sys::Reflect::get(&module, &"start".into())?.dyn_into::<js_sys::Function>()?.call1(&JsValue::NULL, &root)?.dyn_into()
}

#[component]
fn Arrival(g: &'static Glance) -> impl IntoView {
    let fact = |label: &'static str, p: &'static Place, value: String| view! {
        <div><dt>{label}</dt><dd><Crest id=p.id.clone()/>{club(p)}<b>{value}</b></dd></div>
    };
    let points = num(g.leader.value, 0);
    let name = league(g);
    view! {
        <aside class="arrival" aria-label=name>
            <h2 tabindex="-1">{name}</h2>
            <dl>
                {fact(pick("In the lead", "An der Spitze", "In testa"), &g.leader, t!("{points} pts", "{points} Pkt.", "{points} pt"))}
                {fact(pick("Title favourite", "Titelfavorit", "Favorita"), &g.favourite, percent(g.favourite.value))}
                {fact(pick("Surprise", "Überraschung", "Sorpresa"), &g.surprise, signed(g.surprise.value, 0))}
            </dl>
            {g.next.as_ref().map(|n| {
                let part = |class: &'static str, p: f64| view! { <i class=class style=format!("flex-grow:{p}")></i> };
                view! {
                    <a class="outlook tile" href=at(&g.league, "match", &n.slug)>
                        <small>{pick("Next big game", "Nächstes grosses Spiel", "La prossima grande partita")}", "{day(&n.date)}</small>
                        <span class="sides"><span><Crest id=n.home.id.clone()/>{club(&n.home)}</span><span><Crest id=n.away.id.clone()/>{club(&n.away)}</span></span>
                        <span class="split" aria-hidden="true">{part("s-home", n.home.value)}{part("s-draw", n.draw)}{part("s-away", n.away.value)}</span>
                        <span class="split-text"><span>{percent(n.home.value)}</span><span>{pick("Draw", "Remis", "Pari")}" "{percent(n.draw)}</span><span>{percent(n.away.value)}</span></span>
                    </a>
                }
            })}
            <p><a class="pill" href=at(&g.league, "home", "")>{t!("Open the {name}", "{name} öffnen", "Apri la {name}")}</a><button type="button">{pick("Back", "Zurück", "Indietro")}</button></p>
        </aside>
    }
}

#[component]
pub fn Opening() -> impl IntoView {
    let root = NodeRef::<html::Section>::new();
    let playing = RwSignal::new(able());
    let end = StoredValue::new_local(None::<js_sys::Function>);
    Effect::new(move |begun: Option<bool>| {
        let Some(section) = root.get().filter(|_| begun != Some(true) && playing.get_untracked()) else { return begun == Some(true) };
        // The words are painted first.
        request_animation_frame(move || request_animation_frame(move || spawn_local(async move {
            match start(section.into()).await {
                // The reader may have left while it was loading.
                Ok(stop) if end.try_set_value(Some(stop.clone())).is_some() => { let _ = stop.call0(&JsValue::NULL); }
                Ok(_) => {}
                Err(e) => {
                    leptos::logging::warn!("the opening stays still: {e:?}");
                    playing.try_set(false);
                }
            }
        })));
        true
    });
    on_cleanup(move || if let Some(stop) = end.try_get_value().flatten() { let _ = stop.call0(&JsValue::NULL); });

    let first = glances().first();
    let draws = first.map_or(POINTS, |g| g.draws);
    let comma = num(10_000., 0).chars().nth(2).map(String::from);
    let name = first.map_or("", league);
    let clubs = || first.into_iter().flat_map(|g| g.clubs.iter().enumerate());
    let colors = |id: &str| first.and_then(|g| g.clubs.iter().find(|p| p.id == id)).map(|p| p.colors.join(","));
    let mut today: Vec<_> = clubs().collect();
    today.sort_by_key(|(_, p)| p.value as usize);
    let tell = |class: &'static str, title: AnyView, text: AnyView| view! { <div class=class>{title}{text}</div> };
    view! {
        <section class="journey dark" class:playing=playing node_ref=root data-draws=draws data-comma=comma on:still=move |_: web_sys::Event| playing.set(false)><div class="journey-stage">
            <canvas aria-hidden="true"></canvas>
            {tell("tell first", view! { <h1 tabindex="-1">{pick("Football, measured\u{a0}anew.", "Fussball, neu\u{a0}gemessen.", "Il calcio, con un altro\u{a0}metro.")}</h1> }.into_any(),
                view! { <p>{pick("Forecasts, tables and goals from Europe\u{2019}s big leagues. See who is doing better than expected and who is not.", "Prognosen, Tabellen und Tore aus Europas grossen Ligen. Du siehst, wer besser ist als erwartet und wer nicht.", "Previsioni, classifiche e gol dei grandi campionati europei. Scopri chi fa meglio del previsto e chi no.")}</p> }.into_any())}
            {tell("tell beside", view! { <h2><span class="count">{num(draws.into(), 0)}</span>{pick(" seasons played through", " Saisons durchgespielt", " stagioni simulate")}</h2> }.into_any(),
                view! { <p>{move || if playing.get() { view! { {pick("One point stands for ", "Ein Punkt steht für ", "Un punto vale ")}<span class="each">{num((draws / POINTS).into(), 0)}</span>{t!(" simulated seasons of the {name}. It lies with the club that wins them.", " simulierte Saisons der {name}. Er liegt bei dem Klub, der sie gewinnt.", " stagioni simulate di {name}. Si trova dalla squadra che le vince.")} }.into_any() } else {
                    t!("How often each club wins the simulated {name}.", "So oft gewinnt jeder Klub die simulierte {name}.", "Quante volte ogni squadra vince la {name} simulata.").into_any()
                }}</p> }.into_any())}
            <ul class="champions">{first.into_iter().flat_map(|g| &g.titles).map(|(id, chance)| view! {
                <li data-chance=chance.to_string() data-colors=colors(id)><Crest id=id.clone()/><b>{percent(*chance)}</b><span>{crate::data::name(id)}</span></li>
            }).collect_view()}</ul>
            {tell("tell beside", view! { <h2>{pick("Expected. Then it all turned out differently.", "Erwartet. Und dann kam es anders.", "Previsto. Poi è andata diversamente.")}</h2> }.into_any(),
                view! { <p>{move || if playing.get() { t!("The {name}: the prediction made for August on the left, today\u{2019}s table on the right.", "Die {name}: links die Prognose für den Saisonstart, rechts die Tabelle von heute.", "{name}: a sinistra la previsione di inizio stagione, a destra la classifica di oggi.") } else {
                    t!("Today\u{2019}s table of the {name}. The arrows show how many places a club is above or below the prediction.", "Die Tabelle der {name} von heute. Die Pfeile zeigen, wie viele Plätze ein Klub über oder unter der Prognose liegt.", "La classifica di oggi della {name}. Le frecce mostrano di quanti posti una squadra è sopra o sotto la previsione.")
                }}</p> }.into_any())}
            <ul class="expected" aria-hidden="true">{clubs().map(|(i, p)| view! { <li style=format!("--n:{i}")><Crest id=p.id.clone()/></li> }).collect_view()}</ul>
            <ol class="actual">{today.into_iter().map(|(i, p)| {
                let (then, now) = (i + 1, p.value as usize);
                let (class, sign, by) = if then > now { ("up", "\u{25b2}", then - now) } else { ("down", "\u{25bc}", now - then) };
                view! { <li style=format!("--n:{}", now - 1) data-then=then data-now=now>
                    <Crest id=p.id.clone()/><span>{club(p)}</span>
                    {(by > 0).then(|| view! { <i class=class aria-hidden="true">{format!("{sign} {by}")}</i> })}
                    <span class="sr">{t!(", predicted place {then}", ", erwartet Platz {then}", ", previsto posto {then}")}</span>
                </li> }
            }).collect_view()}</ol>
            {tell("tell", view! { <h2>{pick("Which league do you want to see?", "Welche Liga willst du sehen?", "Quale campionato vuoi vedere?")}</h2> }.into_any(), ().into_any())}
            <ul class="worlds">{glances().iter().map(|g| {
                let crests = g.clubs.iter().filter_map(|p| LOGOS.iter().find(|l| l.0 == p.id)).map(|l| format!("./logos/{}", l.1)).collect::<Vec<_>>().join(" ");
                let n = g.clubs.len();
                view! { <li><a href=at(&g.league, "home", "") data-crests=crests><strong>{league(g)}</strong><span>{t!("{n} clubs", "{n} Klubs", "{n} squadre")}</span></a></li> }
            }).collect_view()}</ul>
            {glances().iter().map(|g| view! { <Arrival g=g/> }).collect_view()}
        </div>
        <button type="button" class="ahead">{pick("Straight to the leagues", "Direkt zu den Ligen", "Vai ai campionati")}</button></section>
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_script_finds_its_libraries_and_elements() {
        let script = include_str!("../../../../web/opening/opening.js");
        let libraries = include_str!("../../../../web/opening/libraries.js");
        let (names, _) = script.split_once("import {").and_then(|s| s.1.split_once('}')).expect("an import");
        let exports = &libraries[libraries.rfind("export{").expect("exports")..];
        for name in names.split(',').map(str::trim).filter(|n| !n.is_empty()) {
            assert!(exports.contains(&format!(" as {name}")) || exports.contains(&format!("{name},")) || exports.contains(&format!("{name}}}")), "{name}");
        }
        let page = include_str!("opening.rs");
        for class in ["journey-stage", "tell", "champions", "expected", "actual", "worlds", "arrival", "ahead", "count", "each"] {
            assert!(script.contains(&format!(".{class}")) && page.contains(class), "{class}");
        }
    }
}
