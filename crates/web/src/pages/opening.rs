//! Competition links, a stadium film and the season scenes. The particle animation enhances ordinary links and text.
use super::overview::{club, league};
use crate::data::glances;
use crate::fmt::{num, percent};
use crate::i18n::pick;
use crate::parts::{Crest, LOGOS};
use crate::router::at;
use crate::t;
use leptos::{html, prelude::*};
use wasm_bindgen::{JsCast, JsValue, prelude::Closure};
use wasm_bindgen_futures::{JsFuture, spawn_local};

/// How many points the picture is made of. One stands for `draws / POINTS` simulated seasons.
const POINTS: u32 = 10_000;

/// Loads the script and starts it. Gives back the function that takes everything away again.
async fn start(root: web_sys::Element, next: JsValue) -> Result<js_sys::Function, JsValue> {
    let file = crate::file("", "opening").ok_or("no script")?;
    let url = web_sys::Url::new_with_base(&file, &document().base_uri()?.unwrap_or_default())?.href();
    let load = js_sys::Function::new_with_args("url", "return import(url)");
    let module = JsFuture::from(load.call1(&JsValue::NULL, &url.into())?.dyn_into::<js_sys::Promise>()?).await?;
    js_sys::Reflect::get(&module, &"start".into())?.dyn_into::<js_sys::Function>()?.call2(&JsValue::NULL, &root, &next)?.dyn_into()
}

/// Draws the first screen of a competition into an element, so that its crests can fly there before the page changes.
fn draw_next(into: web_sys::HtmlElement, id: String) {
    let Some(g) = glances().iter().find(|g| g.league == id) else { return };
    let to = |page: &str, entry: &str| at(&g.league, page, entry);
    let view = if id == model::cup::ID {
        super::cup::top(g.draws, g.matchday, g.titles.iter().take(3).map(|(id, chance)| (id.as_str(), String::new(), *chance)).collect(), to)
    } else {
        let clubs = g.clubs.iter().enumerate().map(|(then, p)| (p.id.as_str(), then, p.value as usize - 1)).collect();
        let intro = crate::hero::intro(clubs, RwSignal::new(false), super::home::what(league(g)), super::home::links(to("season", ""), to("forecast", "")));
        view! { <section class="hero telling">{intro}</section> }.into_any()
    };
    leptos::mount::mount_to(into, move || view).forget();
}

#[component]
pub fn Opening() -> impl IntoView {
    let root = NodeRef::<html::Section>::new();
    let playing = RwSignal::new(false);
    let end = StoredValue::new_local(None::<js_sys::Function>);
    Effect::new(move |begun: Option<bool>| {
        let Some(section) = root.get().filter(|_| begun != Some(true)) else { return begun == Some(true) };
        // The words are painted first.
        request_animation_frame(move || request_animation_frame(move || spawn_local(async move {
            let next = Closure::<dyn Fn(web_sys::HtmlElement, String)>::new(draw_next).into_js_value();
            match start(section.into(), next).await {
                // The reader may have left while it was loading.
                Ok(stop) if end.try_set_value(Some(stop.clone())).is_some() => { let _ = stop.call0(&JsValue::NULL); }
                Ok(_) => {}
                Err(e) => {
                    leptos::logging::warn!("the opening stays still: {e:?}");
                    playing.try_set(false);
                    if let Some(section) = root.get() { let _ = section.set_attribute("class", "journey dark static-balls"); }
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
        <section class="journey dark" node_ref=root data-draws=draws data-comma=comma
            on:moving=move |_: web_sys::Event| playing.set(true) on:still=move |_: web_sys::Event| { playing.try_set(false); }>
        <div class="world-stage"><canvas aria-hidden="true"></canvas>
            {tell("tell first", view! { <h1 tabindex="-1">{pick("Football, measured\u{a0}anew.", "Fussball, neu\u{a0}gemessen.", "Il calcio, con un altro\u{a0}metro.")}</h1> }.into_any(),
                view! { <p>{pick("Forecasts, tables and goals from Europe\u{2019}s big leagues.", "Prognosen, Tabellen und Tore aus Europas grossen Ligen.", "Previsioni, classifiche e gol dei grandi campionati europei.")}</p> }.into_any())}
            <ul class="worlds">{glances().iter().map(|g| {
                let hollow = g.league == model::cup::ID;
                let ids: Vec<_> = if hollow { g.titles.iter().take(12).map(|(id, _)| id).collect() } else { g.clubs.iter().map(|p| &p.id).collect() };
                let crests = ids.iter().map(|id| LOGOS.iter().find(|l| l.0 == id.as_str()).map_or_else(|| "-".into(), |l| format!("./logos/{}", l.1))).collect::<Vec<_>>().join(" ");

                view! { <li><a href=at(&g.league, "home", "") data-league=g.league.clone() data-hollow=hollow.then_some("") data-crests=crests><i class="orb" style=format!("--still:url('./balls/{}-still.webp')", g.league) aria-hidden="true"></i><strong>{league(g)}</strong></a></li> }
            }).collect_view()}</ul>
        </div>
        <super::overview::Stadium/>
        <div class="season-scenes"><div class="journey-stage">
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
        </div></div></section>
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
        let page = include_str!("opening.rs").split("#[cfg(test)]").next().unwrap();
        for class in ["journey-stage", "tell", "champions", "expected", "actual", "worlds", "world-stage", "season-scenes", "each", "orb"] {
            assert!(script.contains(&format!(".{class}")) && page.contains(class), "{class}");
        }
    }
}
