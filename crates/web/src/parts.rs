//! Small pieces used on every page.
use crate::browser::tween;
use crate::data::{fixture, game, name, team};
use crate::fmt::{percent, signed, tone};
use crate::i18n::pick;
use crate::router::href;
use crate::t;
use leptos::prelude::*;
use std::sync::OnceLock;

// Clubs with a logo file in `web/logos`, found when the site is built.
include!(concat!(env!("OUT_DIR"), "/logos.rs"));

/// The club's logo, or a badge of our own in its colours where no logo may be used.
#[component]
pub fn Crest(#[prop(into)] id: String) -> impl IntoView {
    if let Some((_, file)) = LOGOS.iter().find(|l| l.0 == id) {
        return view! { <span class="crest" aria-hidden="true"><img src=format!("./logos/{file}") alt="" loading="lazy" decoding="async"/></span> }.into_any();
    }
    let colors = team(&id).map(|t| t.colors.clone()).unwrap_or_default();
    let (a, b) = (colors.first().cloned().unwrap_or("#888".into()), colors.get(1).cloned().unwrap_or("#fff".into()));
    // The field follows the club's shirt, as fans know it.
    let (second, letter, edge): (&str, String, String) = match id.as_str() {
        "CAG" => ("M20 0h20v22H20zM0 22h20v24H0z", "#fff".into(), b.clone()),
        "FRO" => ("M0 30 40 8v13L0 43z", "#fff".into(), b.clone()),
        "LEC" | "SAS" => ("M8.500 0H16v46H8.500zM24 0h7.500v46H24z", "#fff".into(), "#1d1d1f".into()),
        "ROM" => ("M0 0h40v11H0z", "#fff".into(), a.clone()),
        "TOR" => ("", "#fff".into(), a.clone()),
        _ => ("M20 0h20v46H20z", "#fff".into(), "#1d1d1f".into()),
    };
    let initial = id.chars().next().unwrap_or(' ').to_string();
    view! {
        <span class="crest" aria-hidden="true">
            <svg viewBox="0 0 40 46">
                <g class="field"><path fill=a d="M0 0h40v46H0z"/><path fill=b d=second/></g>
                <path d="M20 1.500 37 6v17c0 11-7.400 17.800-17 21.500C10.400 40.800 3 34 3 23V6z" fill="none" stroke="#1d1d1f" stroke-width="1.500"/>
                <text x="20" y="31" text-anchor="middle" fill=letter stroke=edge>{initial}</text>
            </svg>
        </span>
    }
    .into_any()
}

#[component]
pub fn ClubLink(#[prop(into)] id: String) -> impl IntoView {
    view! { <a class="club" href=href("team", &id)><Crest id=id.clone()/><span class="name">{name(&id)}</span></a> }
}

#[component]
pub fn Diff(value: f64, #[prop(default = 1)] digits: usize) -> impl IntoView {
    view! { <span class=format!("diff {}", tone(value, 0.5))>{signed(value, digits)}</span> }
}

/// A number that counts to its new value. Screen readers get the final one.
#[component]
pub fn Rolling(#[prop(into)] value: Signal<f64>, #[prop(default = percent)] format: fn(f64) -> String) -> impl IntoView {
    let shown = tween(value);
    view! { <span aria-hidden="true">{move || format(shown.get())}</span><span class="sr">{move || format(value.get())}</span> }
}

/// Segmented control.
#[component]
pub fn Choice(#[prop(into)] label: String, options: Vec<(&'static str, &'static str)>, #[prop(into)] value: Signal<&'static str>, #[prop(into)] on_pick: Callback<&'static str>) -> impl IntoView {
    view! {
        <div class="choice" role="group" aria-label=label>
            {options.into_iter().map(|(id, text)| view! { <button type="button" aria-pressed=move || (value.get() == id).to_string() on:click=move |_| on_pick.run(id)>{text}</button> }).collect_view()}
        </div>
    }
}

#[derive(Clone)]
pub struct Tip {
    x: f64,
    y: f64,
    title: String,
    rows: Vec<(String, String)>,
}
static TIP: OnceLock<ArcRwSignal<Option<Tip>>> = OnceLock::new();
fn tip_signal() -> &'static ArcRwSignal<Option<Tip>> {
    TIP.get_or_init(|| ArcRwSignal::new(None))
}
pub fn show_tip(e: &web_sys::PointerEvent, title: impl Into<String>, rows: Vec<(String, String)>) {
    tip_signal().set(Some(Tip { x: e.client_x().into(), y: e.client_y().into(), title: title.into(), rows }));
}
pub fn hide_tip() {
    if tip_signal().get_untracked().is_some() {
        tip_signal().set(None);
    }
}

#[component]
pub fn TipLayer() -> impl IntoView {
    for event in ["hashchange", "scroll"] {
        let l = window_event_listener_untyped(event, |_| hide_tip());
        on_cleanup(move || l.remove());
    }
    move || {
        tip_signal().get().map(|t| {
            let wide = window().inner_width().ok().and_then(|w| w.as_f64()).unwrap_or(1000.);
            let left = t.x > wide - 240.;
            let at = format!("left:{}px;top:{}px;{}", t.x + if left { -14. } else { 14. }, (t.y - 14.).max(8.), if left { "transform:translateX(-100%)" } else { "" });
            view! { <div class="tip" role="presentation" style=at><strong>{t.title}</strong>{t.rows.into_iter().map(|(k, v)| view! { <span>{k}<b>{v}</b></span> }).collect_view()}</div> }
        })
    }
}

/// Two clubs and who is likely to win.
#[component]
pub fn Outlook(id: &'static str, #[prop(optional)] plain: bool) -> impl IntoView {
    let (m, f) = (game(id)?, fixture(id)?);
    let part = |class: &'static str, p: f64| view! { <i class=class style=format!("flex-grow:{p}")></i> };
    let body = view! {
        <span class="sides"><span><Crest id=m.home.clone()/>{name(&m.home)}</span><span><Crest id=m.away.clone()/>{name(&m.away)}</span></span>
        <span class="split" aria-hidden="true">{part("s-home", f.p_home)}{part("s-draw", f.p_draw)}{part("s-away", f.p_away)}</span>
        <span class="split-text"><span>{percent(f.p_home)}</span><span>{pick("Draw", "Remis", "Pari")}" "{percent(f.p_draw)}</span><span>{percent(f.p_away)}</span></span>
    };
    let label = { let (h, a) = (name(&m.home), name(&m.away)); t!("{h} against {a}: preview", "{h} gegen {a}: Vorschau", "{h} contro {a}: anteprima") };
    Some(if plain { view! { <div class="outlook">{body}</div> }.into_any() } else { view! { <a class="outlook tile" href=href("match", id)><span class="sr">{label}</span>{body}</a> }.into_any() })
}
