//! Small pieces used on every page.
use crate::browser::tween;
use crate::data::{fixture, game, name};
use crate::fmt::{percent, signed, tone};
use crate::i18n::pick;
use crate::router::href;
use crate::t;
use leptos::prelude::*;
use std::sync::OnceLock;

// Clubs with a crest in `web/crests`, found when the site is built.
include!(concat!(env!("OUT_DIR"), "/logos.rs"));

/// Address of a club's crest. The small one is sharp up to about 60 pixels, also on a phone.
pub fn crest(id: &str, large: bool) -> Option<String> {
    LOGOS.contains(&id).then(|| format!("./crests/{id}{}.webp", if large { "" } else { "-s" }))
}

/// The club's logo. Without a file for it the place stays empty.
#[component]
pub fn Crest(#[prop(into)] id: String, #[prop(optional)] large: bool) -> impl IntoView {
    let logo = crest(&id, large).map(|file| view! { <img src=file alt="" loading="lazy" decoding="async"/> });
    view! { <span class="crest" aria-hidden="true">{logo}</span> }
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
    let l = window_event_listener_untyped("scroll", |_| hide_tip());
    on_cleanup(move || l.remove());
    move || {
        tip_signal().get().map(|t| {
            let wide = window().inner_width().ok().and_then(|w| w.as_f64()).unwrap_or(1000.);
            let left = t.x > wide - 240.;
            let at = format!("left:{}px;top:{}px;{}", t.x + if left { -14. } else { 14. }, (t.y - 14.).max(8.), if left { "transform:translateX(-100%)" } else { "" });
            view! { <div class="tip" role="presentation" style=at><strong>{t.title}</strong>{t.rows.into_iter().map(|(k, v)| view! { <span>{k}<b>{v}</b></span> }).collect_view()}</div> }
        })
    }
}

/// Two clubs with the chances of a home win, a draw and an away win.
pub fn chances(home: &str, away: &str, [h, d, a]: [f64; 3]) -> impl IntoView + use<> {
    let part = |class: &'static str, p: f64| view! { <i class=class style=format!("flex-grow:{p}")></i> };
    view! {
        <span class="sides"><span><Crest id=home.to_string()/>{name(home)}</span><span><Crest id=away.to_string()/>{name(away)}</span></span>
        <span class="split" aria-hidden="true">{part("s-home", h)}{part("s-draw", d)}{part("s-away", a)}</span>
        <span class="split-text"><span>{percent(h)}</span><span>{pick("Draw", "Remis", "Pari")}" "{percent(d)}</span><span>{percent(a)}</span></span>
    }
}

/// Two clubs and who is likely to win.
#[component]
pub fn Outlook(id: &'static str, #[prop(optional)] plain: bool) -> impl IntoView {
    let (m, f) = (game(id)?, fixture(id)?);
    let body = chances(&m.home, &m.away, [f.p_home, f.p_draw, f.p_away]);
    let label = { let (h, a) = (name(&m.home), name(&m.away)); t!("{h} against {a}: preview", "{h} gegen {a}: Vorschau", "{h} contro {a}: anteprima") };
    Some(if plain { view! { <div class="outlook">{body}</div> }.into_any() } else { view! { <a class="outlook tile" href=href("match", id)><span class="sr">{label}</span>{body}</a> }.into_any() })
}
