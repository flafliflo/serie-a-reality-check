//! Plays the rest of the season in the visitor's browser, with their own picks for the next games.
use crate::browser::now_ms;
use crate::data::{fc, name, next_round, site};
use crate::fmt::{num, percent, signed};
use crate::i18n::pick;
use crate::parts::{Choice, Crest};
use crate::t;
use leptos::prelude::*;
use model::math::Rng;
use model::sim::{Simulator, State, Tally, Tie, Winner};
use model::types::TeamForecast;
use std::collections::BTreeMap;

const SEASONS: u32 = 10_000;
const BATCH: u32 = 250;

type Picks = BTreeMap<&'static str, Winner>;

fn ties(picks: &Picks) -> Vec<Tie> {
    let place = |id: &str| fc().posterior.teams.iter().position(|t| t == id).expect("a club of the season");
    site().matches.iter().map(|m| Tie {
        home: place(&m.home),
        away: place(&m.away),
        state: m.score.map(|(x, y)| State::Played(x, y)).or_else(|| picks.get(m.id.as_str()).map(|w| State::Picked(*w))).unwrap_or(State::Open),
    }).collect()
}

#[component]
pub fn WhatIf() -> impl IntoView {
    let picks = RwSignal::new(Picks::new());
    let result = RwSignal::new(Vec::<TeamForecast>::new());
    let done = RwSignal::new(0u32);
    let took = RwSignal::new(0f64);
    let metric = RwSignal::new("title");
    let round = StoredValue::new(0u32);
    let run = move || {
        round.update_value(|r| *r += 1);
        let id = round.get_value();
        let games = ties(&picks.get_untracked());
        let mut tally = Tally::new(fc().posterior.teams.len());
        let mut rng = Rng::new(js_sys::Date::now() as u64);
        let start = now_ms();
        let count = StoredValue::new(0u32);
        // One batch per frame keeps the page smooth and shows the odds settling.
        type Again = std::rc::Rc<std::cell::RefCell<Option<Box<dyn FnMut()>>>>;
        let again: Again = Default::default();
        let handle = again.clone();
        *again.borrow_mut() = Some(Box::new(move || {
            if round.try_get_value() != Some(id) {
                return;
            }
            let frame = now_ms();
            while now_ms() - frame < 12. && count.get_value() < SEASONS {
                Simulator { posterior: &fc().posterior, ties: &games }.run(BATCH, &mut rng, &mut tally, None);
                count.update_value(|c| *c += BATCH);
            }
            result.set((0..fc().posterior.teams.len()).map(|i| tally.team(i)).collect());
            done.set(count.get_value());
            took.set(now_ms() - start);
            if count.get_value() < SEASONS {
                let next = handle.clone();
                request_animation_frame(move || {
                    let f = next.borrow_mut().take();
                    if let Some(mut f) = f {
                        f();
                        next.borrow_mut().get_or_insert(f);
                    }
                });
            }
        }));
        let first = again.borrow_mut().take();
        if let Some(mut f) = first {
            f();
            *again.borrow_mut() = Some(f);
        }
    };
    let value = move |t: &TeamForecast| match metric.get() { "title" => t.title, "top4" => t.top4, _ => t.relegation };
    let before = move |id: &str| { let t = &fc().current.teams[id]; match metric.get() { "title" => t.title, "top4" => t.top4, _ => t.relegation } };
    let rows = move || {
        let list = result.get();
        let mut rows: Vec<(usize, f64)> = list.iter().map(value).enumerate().collect();
        rows.sort_by(|a, b| b.1.total_cmp(&a.1));
        rows.into_iter().take(8).map(|(i, p)| {
            let id = fc().posterior.teams[i].as_str();
            let d = (p - before(id)) * 100.;
            let moved = if d.abs() >= 1. { signed(d, 0) } else { String::new() };
            let tone = if d >= 1. { "above" } else if d <= -1. { "below" } else { "even" };
            view! { <li><Crest id=id/><span class="name">{name(id)}</span><span class="lane" aria-hidden="true"><i style=format!("width:{:.1}%", p * 100.)></i></span><span class="num">{percent(p)}</span><span class=format!("num diff {tone}")>{moved}</span></li> }
        }).collect_view()
    };
    let games = next_round().into_iter().map(|m| {
        let id = m.id.as_str();
        let button = move |w: Winner, label: AnyView, text: String| view! {
            <button type="button" aria-label=text aria-pressed=move || (picks.get().get(id) == Some(&w)).to_string() on:click=move |_| {
                picks.update(|p| if p.get(id) == Some(&w) { p.remove(id); } else { p.insert(id, w); });
                run();
            }>{label}</button>
        };
        let (h, a) = (name(&m.home), name(&m.away));
        view! {
            <li role="group" aria-label=format!("{h} \u{2013} {a}")>
                {button(Winner::Home, view! { <Crest id=m.home.clone()/><span class="name">{h.clone()}</span> }.into_any(), t!("{h} win", "{h} gewinnt", "Vince {h}"))}
                {button(Winner::Draw, view! { <span>{pick("Draw", "Remis", "Pari")}</span> }.into_any(), t!("Draw", "Unentschieden", "Pareggio"))}
                {button(Winner::Away, view! { <span class="name">{a.clone()}</span><Crest id=m.away.clone()/> }.into_any(), t!("{a} win", "{a} gewinnt", "Vince {a}"))}
            </li>
        }
    }).collect_view();
    Effect::new(move |_| run());
    view! {
        <div class="whatif">
            <ul class="picks">{games}</ul>
            <div class="outcome">
                <Choice label=pick("Chance of", "Chance auf", "Probabilità di") options=vec![("title", pick("Title", "Titel", "Scudetto")), ("top4", pick("Top four", "Top 4", "Prime 4")), ("relegation", pick("Relegation", "Abstieg", "Retrocessione"))] value=metric on_pick=move |v| metric.set(v)/>
                <ol class="odds">{rows}</ol>
                <p class="fine" role="status">{move || {
                    let (n, s) = (num(f64::from(done.get()), 0), num(took.get() / 1000., 1));
                    t!("{n} seasons played on your device in {s} s. The small numbers show the change in percentage points.", "{n} Saisons auf deinem Gerät gespielt, in {s} s. Die kleinen Zahlen zeigen die Änderung in Prozentpunkten.", "{n} stagioni giocate sul tuo dispositivo in {s} s. I numeri piccoli mostrano la variazione in punti percentuali.")
                }}</p>
                <button type="button" class="link" hidden=move || picks.get().is_empty() on:click=move |_| { picks.set(Picks::new()); run(); }>{pick("Clear my picks", "Meine Tipps löschen", "Azzera i pronostici")}</button>
            </div>
        </div>
    }
}
