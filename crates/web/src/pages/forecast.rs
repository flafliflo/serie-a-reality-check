use crate::browser::flip;
use crate::chart::{LineChart, Look, Series};
use crate::data::{august, fc, ids, name, now, rules};
use crate::fmt::{num, ordinal, percent};
use crate::i18n::{pick, the_title, title_word};
use crate::parts::{Choice, ClubLink, Rolling, hide_tip, show_tip};
use crate::router::replace;
use crate::sim::WhatIf;
use crate::t;
use leptos::html::Tbody;
use leptos::prelude::*;
use model::types::TeamForecast;

fn metrics() -> Vec<(&'static str, &'static str)> {
    vec![("title", title_word()), ("top4", pick("Top four", "Top 4", "Prime 4")), ("relegation", pick("Relegation", "Abstieg", "Retrocessione"))]
}
fn value(t: &TeamForecast, metric: &str) -> f64 {
    match metric { "title" => t.title, "top4" => t.top4, _ => t.relegation }
}

/// The heat strip in words: the most likely final place and its chance.
fn likeliest(t: &TeamForecast) -> String {
    let (k, p) = t.positions.iter().copied().enumerate().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or_default();
    let (n, o, p) = (k + 1, ordinal(k + 1), percent(p));
    t!("Most likely {o}: {p}", "Am ehesten Platz {n}: {p}", "Più probabile: {o} posizione, {p}")
}

#[component]
fn FinalTable() -> impl IntoView {
    let when = RwSignal::new("now");
    let metric = RwSignal::new("title");
    let body = NodeRef::<Tbody>::new();
    let source = move |id: &str| if when.get() == "now" { now(id) } else { august(id) };
    let order = move || {
        let mut v: Vec<&'static str> = ids().collect();
        v.sort_by(|a, b| source(a).exp_rank.total_cmp(&source(b).exp_rank));
        v
    };
    let place = Memo::new(move |_| order());
    view! {
        <div class="controls">
            <Choice label=pick("Forecast date", "Stand der Prognose", "Data della previsione") options=vec![("now", pick("Now", "Jetzt", "Ora")), ("august", pick("August", "August", "Agosto"))] value=when on_pick=move |v| flip(body.get_untracked().map(|b| (*b).clone().into()), move || when.set(v))/>
            <Choice label=pick("Chance of", "Chance auf", "Probabilità di") options=metrics() value=metric on_pick=move |v| metric.set(v)/>
        </div>
        <table class="final">
            <thead><tr>
                <th scope="col"><span class="sr">{pick("Place", "Platz", "Posizione")}</span></th><th scope="col">{pick("Club", "Klub", "Club")}</th>
                <th scope="col" class="wide">{let n = rules().clubs; t!("Final place, 1st to {n}th", "Endplatz, 1 bis {n}", "Posizione finale, da 1 a {n}")}</th>
                <th scope="col" class="num">{pick("Points", "Punkte", "Punti")}</th>
                <th scope="col" class="num">{move || metrics().into_iter().find(|m| m.0 == metric.get()).map(|m| m.1)}</th>
            </tr></thead>
            <tbody node_ref=body>
                <For each=move || place.get() key=|id| *id let:id>
                    <tr data-key=id>
                        <td class="place">{move || place.get().iter().position(|x| *x == id).map_or(0, |i| i + 1)}</td>
                        <th scope="row"><ClubLink id=id/></th>
                        <td class="wide"><span class="heat" aria-hidden="true">{move || source(id).positions.iter().enumerate().map(|(k, p)| {
                            let p = *p;
                            view! { <i style=format!("--p:{:.3}", (p / 0.75).sqrt().min(1.)) on:pointerenter=move |e| { let o = ordinal(k + 1); show_tip(&e, name(id), vec![(t!("Finish {o}", "Platz {o}", "{o} posizione"), percent(p))]) } on:pointerleave=move |_| hide_tip()></i> }
                        }).collect_view()}</span><span class="sr">{move || likeliest(source(id))}</span></td>
                        <td class="num"><Rolling value=Signal::derive(move || source(id).exp_points) format=|n| num(n, 0)/></td>
                        <td class="num strong"><Rolling value=Signal::derive(move || value(source(id), metric.get()))/></td>
                    </tr>
                </For>
            </tbody>
        </table>
        {rules().playoff.map(|n| { let o = ordinal(n); let below = rules().below; view! { <p class="fine center">{t!("Relegation means the direct places. The club that finishes {o} plays off against the third of the {below}, which is not counted here.", "Abstieg heisst hier direkter Abstieg. Der Klub auf Platz {n} spielt noch gegen den Dritten der {below}, das ist nicht eingerechnet.", "Retrocessione significa retrocessione diretta. Chi arriva in {o} posizione gioca lo spareggio contro la terza della {below}, qui non incluso.")}</p> } })}
    }
}

#[component]
fn History() -> impl IntoView {
    let metric = RwSignal::new("title");
    view! {
        <div class="controls"><Choice label=pick("Chance of", "Chance auf", "Probabilità di") options=metrics() value=metric on_pick=move |v| metric.set(v)/></div>
        {move || {
            let m = metric.get();
            let mut order: Vec<&'static str> = ids().collect();
            order.sort_by(|a, b| value(now(b), m).total_cmp(&value(now(a), m)));
            let mut series: Vec<Series> = order.iter().enumerate().map(|(i, id)| Series {
                name: name(id),
                values: std::iter::once(value(august(id), m)).chain(fc().snapshots.iter().map(|s| { let o = &s.teams[*id]; match m { "title" => o.title, "top4" => o.top4, _ => o.relegation } })).collect(),
                look: match i { 0 => Look::Strong, 1..4 => Look::Plain, _ => Look::Quiet },
            }).collect();
            series.reverse();
            view! { <LineChart series=series format=percent label=pick("How the odds have moved after each matchday", "Wie sich die Chancen nach jedem Spieltag verändert haben", "Come sono cambiate le probabilità dopo ogni giornata")/> }
        }}
        <p class="fine">{pick("The four clubs with the highest chance today are named.", "Beschriftet: die vier Klubs mit den besten Chancen heute.", "Sono indicati i quattro club con la probabilità più alta oggi.")}</p>
    }
}

#[component]
pub fn ForecastPage(tab: String) -> impl IntoView {
    let tabs = vec![("table", pick("Table", "Tabelle", "Classifica")), ("play", pick("Play yourself", "Selbst spielen", "Gioca tu")), ("history", pick("History", "Verlauf", "Andamento"))];
    let first = tabs.iter().find(|t| t.0 == tab).map_or("table", |t| t.0);
    let shown = RwSignal::new(first);
    let mut race: Vec<&'static str> = ids().collect();
    race.sort_by(|a, b| now(b).title.total_cmp(&now(a).title));
    let (club, chance, title) = (name(race[0]), percent(now(race[0]).title), the_title());
    view! {
        <header class="wrap opening">
            <h1 tabindex="-1">{t!("{club}: {chance} for the title.", "{club}: {chance} für den Titel.", "{club}: {chance} di vincere {title}.")}</h1>
            <Choice label=pick("View", "Ansicht", "Vista") options=tabs value=shown on_pick=move |v| { shown.set(v); replace(&crate::router::to("forecast", v)); }/>
        </header>
        <section class="wrap">{move || match shown.get() {
            "play" => view! { <p class="lead center">{pick("Pick the winners. Your browser then plays the season 10,000 times.", "Tippe die Sieger. Dein Browser spielt die Saison dann 10\u{2019}000 Mal durch.", "Scegli chi vince. Il tuo browser gioca poi la stagione 10.000 volte.")}</p><WhatIf/> }.into_any(),
            "history" => view! { <History/> }.into_any(),
            _ => view! { <FinalTable/> }.into_any(),
        }}</section>
    }
}
