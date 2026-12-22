//! The season as a race: scrolling moves through the matchdays.
use crate::data::{diff_at, latest, name, predicted_order, table};
use crate::fmt::{matchday, signed, tone};
use crate::i18n::pick;
use crate::parts::Crest;
use crate::router::href;
use leptos::html::{Input, Section};
use leptos::prelude::*;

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
                        <p class="keys"><span class="above"><i></i>{pick("ahead", "darüber", "sopra")}</span><span class="below"><i></i>{pick("behind", "darunter", "sotto")}</span><span class="tick"><i></i>{pick("predicted points", "erwartete Punkte", "punti previsti")}</span></p>
                    </header>
                    <ol>{rows}</ol>
                    <input node_ref=slider type="range" min="0" max=last prop:value=move || day.get().to_string() aria-label=pick("Matchday", "Spieltag", "Giornata")
                        aria-valuetext=move || matchday(day.get()) on:input=move |e| jump(event_target_value(&e).parse().unwrap_or(0))/>
                </div>
            </div>
        </section>
    }
}
