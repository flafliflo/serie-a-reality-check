//! The season as a race: scrolling moves through the matchdays.
use crate::browser::calm;
use crate::data::{diff_at, latest, name, predicted_order, table};
use crate::fmt::{matchday, signed, tone};
use crate::i18n::pick;
use crate::parts::Crest;
use crate::router::href;
use leptos::html::{Input, Section};
use leptos::prelude::*;
use std::time::Duration;
use wasm_bindgen::JsCast;

/// How long the season takes when it plays by itself, in milliseconds.
const SEASON: u64 = 9000;

#[component]
pub fn Replay() -> impl IntoView {
    let section = NodeRef::<Section>::new();
    let slider = NodeRef::<Input>::new();
    let day = RwSignal::new(0usize);
    let last = latest();
    // Where the section starts, and how far one can scroll inside it.
    let span = move || {
        let el = section.get_untracked()?;
        let view = window().inner_height().ok()?.as_f64()?;
        let top = el.get_bounding_client_rect().top() + window().scroll_y().ok()?;
        Some((top, f64::from(el.offset_height()) - view))
    };
    let update = move || {
        let Some((top, length)) = span() else { return };
        let p = ((window().scroll_y().unwrap_or(0.) - top) / length.max(1.)).clamp(0., 1.);
        let k = (p * last as f64).round() as usize;
        if day.get_untracked() != k {
            day.set(k);
        }
    };
    for event in ["scroll", "resize"] {
        let l = window_event_listener_untyped(event, move |_| update());
        on_cleanup(move || l.remove());
    }
    let jump = move |k: usize| {
        if let Some((top, length)) = span() {
            window().scroll_to_with_x_and_y(0., top + length * k as f64 / last as f64);
        }
    };
    // Plays by moving the page, so that scrolling, slider and rows always say the same.
    let clock = StoredValue::new(None::<IntervalHandle>);
    let playing = RwSignal::new(false);
    let stop = move || {
        if let Some(c) = clock.try_update_value(Option::take).flatten() {
            c.clear();
            playing.set(false);
        }
    };
    let play = move |_| {
        if playing.get_untracked() {
            return stop();
        }
        if calm() {
            return jump(last);
        }
        let from = if day.get_untracked() >= last { 0 } else { day.get_untracked() };
        jump(from);
        let at = StoredValue::new(from);
        let step = move || {
            let k = at.get_value() + 1;
            at.set_value(k);
            jump(k.min(last));
            if k >= last {
                stop();
            }
        };
        clock.set_value(set_interval_with_handle(step, Duration::from_millis(SEASON / last.max(1) as u64)).ok());
        playing.set(true);
    };
    // Whoever takes over the page stops it. The button itself answers with its click.
    for event in ["wheel", "touchstart", "keydown"] {
        let l = window_event_listener_untyped(event, move |e| {
            let own = e.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()).is_some_and(|t| t.closest(".playback").ok().flatten().is_some());
            if !own {
                stop();
            }
        });
        on_cleanup(move || l.remove());
    }
    on_cleanup(move || if let Some(c) = clock.try_update_value(Option::take).flatten() { c.clear() });
    let order = Memo::new(move |_| if day.get() == 0 { predicted_order() } else { table(day.get()).iter().map(|r| r.id).collect::<Vec<_>>() });
    let most = f64::from(table(last)[0].points.max(1)) * 1.1;
    let rows = predicted_order().into_iter().map(|id| {
        let place = Signal::derive(move || order.get().iter().position(|x| *x == id).unwrap_or(0));
        let points = Signal::derive(move || if day.get() == 0 { 0 } else { table(day.get()).iter().find(|r| r.id == id).map_or(0, |r| r.points) });
        let diff = Signal::derive(move || diff_at(id, day.get()));
        view! {
            <li style=move || format!("--i:{}", place.get())>
                <a href=href("team", id)>
                    <span class="place">{move || place.get() + 1}</span><Crest id=id/><span class="name">{name(id)}</span>
                    <span class="lane" aria-hidden="true">
                        <i class=move || tone(diff.get(), 0.5) style=move || format!("width:{:.1}%", f64::from(points.get()) / most * 100.)></i>
                        <u style=move || format!("left:{:.1}%", (f64::from(points.get()) - diff.get()) / most * 100.)></u>
                    </span>
                    <span class="num">{move || points.get()}</span>
                    <span class=move || format!("num diff {}", tone(diff.get(), 0.5))>{move || if day.get() == 0 { String::new() } else { signed(diff.get(), 0) }}</span>
                </a>
            </li>
        }
    }).collect_view();
    view! {
        <section class="replay" node_ref=section style=format!("--days:{last}")>
            <div class="pin">
                <div class="wrap">
                    <header>
                        <h2>{move || if day.get() == 0 { pick("August. The prediction.", "August. Die Prognose.", "Agosto. La previsione.").into() } else { matchday(day.get()) }}</h2>
                        <button type="button" class="playback" on:click=play>
                            <svg viewBox="0 0 14 14" aria-hidden="true"><path d=move || if playing.get() { "M3 2h3v10H3zM8 2h3v10H8z" } else { "M3 1.500v11l9.500-5.500z" }/></svg>
                            <span>{move || if playing.get() { pick("Pause", "Pause", "Pausa") } else { pick("Play the season", "Saison abspielen", "Guarda la stagione") }}</span>
                        </button>
                        <p class="keys"><span class="above"><i></i>{pick("ahead", "darüber", "sopra")}</span><span class="below"><i></i>{pick("behind", "darunter", "sotto")}</span><span class="tick"><i></i>{pick("predicted points", "erwartete Punkte", "punti previsti")}</span></p>
                    </header>
                    <ol>{rows}</ol>
                    <input node_ref=slider type="range" min="0" max=last prop:value=move || day.get().to_string() aria-label=pick("Matchday", "Spieltag", "Giornata")
                        aria-valuetext=move || matchday(day.get()) on:pointerdown=move |_| stop() on:input=move |e| jump(event_target_value(&e).parse().unwrap_or(0))/>
                </div>
            </div>
        </section>
    }
}
