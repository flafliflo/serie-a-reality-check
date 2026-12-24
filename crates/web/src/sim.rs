//! Plays the rest of the season in the visitor's browser, with their own picks for the next games.
use crate::browser::now_ms;
use crate::data::{fc, name, next_round, rules, site};
use crate::fmt::{num, percent, signed};
use crate::i18n::{pick, title_word};
use crate::parts::{Choice, Crest};
use crate::t;
use leptos::prelude::*;
use model::math::Rng;
use model::record::{Tips, read_tips, write_tips};
use model::sim::{Simulator, State, Tally, Tie, Winner};
use model::site::SiteMatch;
use model::types::TeamForecast;

/// What the chances can be shown for. The past ones know no places beyond the fourth.
pub fn metrics(europe: bool) -> Vec<(&'static str, &'static str)> {
    let mut all = vec![("title", title_word()), ("top4", pick("Top four", "Top 4", "Prime 4")), ("relegation", pick("Relegation", "Abstieg", "Retrocessione"))];
    if europe {
        all.insert(2, ("europe", pick("Europe", "Europa", "Europa")));
    }
    all
}

pub fn value(t: &TeamForecast, metric: &str) -> f64 {
    match metric { "title" => t.title, "top4" => t.top4, "europe" => t.europe(), _ => t.relegation }
}

pub fn europe_note() -> &'static str {
    pick("Europe means places 1 to 6. The winner of the national cup can shift them.", "Europa heisst Platz 1 bis 6. Der Pokalsieger kann das verschieben.", "Europa significa posti da 1 a 6. Chi vince la coppa nazionale può spostarli.")
}

const SEASONS: u32 = 10_000;
const BATCH: u32 = 250;

fn key() -> String {
    format!("tips/{}/{}", site().competition, site().season)
}

fn stored_tips() -> Option<Tips> {
    let text = crate::i18n::storage()?.get_item(&key()).ok()?.unwrap_or_default();
    Some(read_tips(&text, &site().matches))
}

pub fn saved_tips() -> Tips {
    stored_tips().unwrap_or_default()
}

/// A game can be tipped until it starts, or on its whole day if the time is not known.
fn open(m: &SiteMatch) -> bool {
    if m.score.is_some() {
        return false;
    }
    let now = js_sys::Date::new_0();
    if let Some(k) = &m.kickoff {
        return js_sys::Date::parse(k) > now.get_time();
    }
    let today = format!("{:04}-{:02}-{:02}", now.get_full_year(), now.get_month() + 1, now.get_date());
    m.date >= today
}

/// Starts from what is stored, because another tab may have changed it.
fn change_tips(picks: RwSignal<Tips>, change: impl FnOnce(&mut Tips)) {
    let mut tips = stored_tips().unwrap_or_else(|| picks.get_untracked());
    change(&mut tips);
    if let Some(s) = crate::i18n::storage() {
        let _ = s.set_item(&key(), &write_tips(&tips));
    }
    picks.set(tips);
}

fn ties(picks: &Tips) -> Vec<Tie> {
    let place = |id: &str| fc().posterior.teams.iter().position(|t| t == id).expect("a club of the season");
    site().matches.iter().map(|m| Tie {
        home: place(&m.home),
        away: place(&m.away),
        state: m.score.map(|(x, y)| State::Played(x, y)).or_else(|| picks.get(m.id.as_str()).map(|w| State::Picked([Winner::Home, Winner::Draw, Winner::Away][usize::from(*w)]))).unwrap_or(State::Open),
    }).collect()
}

/// Runs a step now and again on every frame, as long as it returns true.
fn each_frame(mut step: impl FnMut() -> bool + 'static) {
    if step() {
        request_animation_frame(move || each_frame(step));
    }
}

#[component]
pub fn WhatIf() -> impl IntoView {
    let picks = RwSignal::new(saved_tips());
    let tick = RwSignal::new(());
    if let Ok(timer) = set_interval_with_handle(move || tick.set(()), std::time::Duration::from_secs(20)) {
        on_cleanup(move || timer.clear());
    }
    let result = RwSignal::new(Vec::<TeamForecast>::new());
    let done = RwSignal::new(0u32);
    let took = RwSignal::new(0f64);
    let metric = RwSignal::new("title");
    let round = StoredValue::new(0u32);
    let run = move || {
        round.update_value(|r| *r += 1);
        let id = round.get_value();
        let games = ties(&picks.get_untracked());
        let mut tally = Tally::new(fc().posterior.teams.len(), rules());
        let mut rng = Rng::new(js_sys::Date::now() as u64);
        let mut count = 0;
        let start = now_ms();
        // One batch per frame keeps the page smooth and shows the odds settling.
        let step = move || {
            if round.try_get_value() != Some(id) {
                return false;
            }
            let frame = now_ms();
            while now_ms() - frame < 12. && count < SEASONS {
                Simulator { posterior: &fc().posterior, ties: &games, rules: rules() }.run(BATCH, &mut rng, &mut tally, None);
                count += BATCH;
            }
            result.set((0..fc().posterior.teams.len()).map(|i| tally.team(i)).collect());
            done.set(count);
            took.set(now_ms() - start);
            count < SEASONS
        };
        // The pressed button is painted first: the second frame comes after that.
        request_animation_frame(move || request_animation_frame(move || each_frame(step)));
    };
    let before = move |id: &str| value(&fc().current.teams[id], metric.get());
    let rows = move || {
        let list = result.get();
        let mut rows: Vec<(usize, f64)> = list.iter().map(|t| value(t, metric.get())).enumerate().collect();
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
            <button type="button" aria-label=text disabled=move || { tick.track(); !open(m) }
                aria-pressed=move || picks.with(|p| p.get(id) == Some(&(w as u8))).to_string() on:click=move |_| {
                if !open(m) { return; }
                change_tips(picks, |p| if p.get(id) == Some(&(w as u8)) { p.remove(id); } else { p.insert(id.into(), w as u8); });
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
            <div><ul class="picks">{games}</ul>
            <p class="fine">{pick("Your tips stay on this device. After the games, your record shows whether you beat the model.", "Deine Tipps bleiben auf diesem Gerät. Nach den Spielen zeigt die Bilanz, ob du besser warst als das Modell.", "I tuoi pronostici restano su questo dispositivo. Dopo le partite, il bilancio mostra se hai battuto il modello.")}</p></div>
            <div class="outcome">
                <Choice label=pick("Chance of", "Chance auf", "Probabilità di") options=metrics(true) value=metric on_pick=move |v| metric.set(v)/>
                <ol class="odds">{rows}</ol>
                <p class="fine" hidden=move || metric.get() != "europe">{europe_note()}</p>
                <p class="fine" role="status">{move || {
                    let (n, s) = (num(f64::from(done.get()), 0), num(took.get() / 1000., 1));
                    t!("{n} seasons played on your device in {s} s. The small numbers show the change in percentage points.", "{n} Saisons in {s} s auf deinem Gerät gespielt. Kleine Zahlen: Änderung in Prozentpunkten.", "{n} stagioni giocate sul tuo dispositivo in {s} s. I numeri piccoli mostrano la variazione in punti percentuali.")
                }}</p>
                <button type="button" class="link" hidden=move || { tick.track(); picks.with(|p| !site().matches.iter().any(|m| p.contains_key(&m.id) && open(m))) }
                    on:click=move |_| {
                        change_tips(picks, |p| { for m in site().matches.iter().filter(|m| open(m)) { p.remove(&m.id); } });
                        run();
                    }>{pick("Clear my picks", "Meine Tipps löschen", "Azzera i pronostici")}</button>
            </div>
        </div>
    }
}
