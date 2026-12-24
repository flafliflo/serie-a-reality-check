use crate::browser::flip;
use crate::chart::{LineChart, Look, Series};
use crate::data::{august, fc, ids, name, now, rules, site};
use crate::fmt::{day, num, ordinal, percent};
use crate::i18n::{pick, the_title};
use crate::parts::{Choice, ClubLink, Rolling, hide_tip, show_tip};
use crate::router::{href, replace, to};
use crate::sim::{WhatIf, europe_note, metrics, value};
use crate::t;
use leptos::html::Tbody;
use leptos::prelude::*;
use model::record;
use model::types::TeamForecast;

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
            <Choice label=pick("Chance of", "Chance auf", "Probabilità di") options=metrics(true) value=metric on_pick=move |v| metric.set(v)/>
        </div>
        <table class="final">
            <thead><tr>
                <th scope="col"><span class="sr">{pick("Place", "Platz", "Posizione")}</span></th><th scope="col">{pick("Club", "Klub", "Club")}</th>
                <th scope="col" class="wide">{let n = rules().clubs; t!("Final place, 1st to {n}th", "Endplatz, 1 bis {n}", "Posizione finale, da 1 a {n}")}</th>
                <th scope="col" class="num">{pick("Points", "Punkte", "Punti")}</th>
                <th scope="col" class="num">{move || metrics(true).into_iter().find(|m| m.0 == metric.get()).map(|m| m.1)}</th>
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
        <p class="fine center" hidden=move || metric.get() != "europe">{europe_note()}</p>
        {rules().playoff.map(|n| { let o = ordinal(n); let below = rules().below; view! { <p class="fine center">{t!("Relegation means the direct places. The club that finishes {o} plays off against the third of the {below}, which is not counted here.", "Abstieg heisst hier direkter Abstieg. Der Klub auf Platz {n} spielt noch gegen den Dritten der {below}, das ist nicht eingerechnet.", "Retrocessione significa retrocessione diretta. Chi arriva in {o} posizione gioca lo spareggio contro la terza della {below}, qui non incluso.")}</p> } })}
    }
}

#[component]
fn History() -> impl IntoView {
    let metric = RwSignal::new("title");
    view! {
        <div class="controls"><Choice label=pick("Chance of", "Chance auf", "Probabilità di") options=metrics(false) value=metric on_pick=move |v| metric.set(v)/></div>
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

/// Every call of the season against the results.
#[component]
fn Record() -> impl IntoView {
    let games = || site().matches.iter();
    let (hits, n) = record::calls(games());
    if n == 0 {
        return view! { <p class="soft center">{pick("Nothing to count yet.", "Noch gibt es nichts zu zählen.", "Non c\u{2019}è ancora nulla da contare.")}</p> }.into_any();
    }
    let (you, model, total) = record::tip_record(&crate::sim::saved_tips(), &site().matches);
    let home = record::home_wins(games());
    let groups = record::calibration(games()).into_iter().zip(["<20%", "20\u{2013}40%", "40\u{2013}60%", ">60%"]).filter(|(g, _)| g.n > 0).map(|(g, range)| {
        let said = percent(g.said);
        view! { <tr>
            <th scope="row">{range}<small>{t!("average {said}", "im Schnitt {said}", "in media {said}")}</small></th>
            <td><span class="lane" aria-hidden="true"><i style=format!("width:{:.1}%", g.came * 100.)></i><u style=format!("left:{:.1}%", g.said * 100.)></u></span></td>
            <td class="num strong">{percent(g.came)}</td><td class="num soft">{g.n}</td>
        </tr> }
    }).collect_view();
    let misses = record::misses(games(), 5).into_iter().map(|(m, p)| {
        let (x, y) = m.score.unwrap_or_default();
        view! { <tr><th scope="row"><a class="miss" href=href("match", &m.id)>{format!("{} \u{2013} {} {x}:{y}", name(&m.home), name(&m.away))}<small>{day(&m.date)}</small></a></th><td class="num strong">{percent(p)}</td></tr> }
    }).collect_view();
    let since = day(record::PUBLISHED_SINCE);
    view! {
        <div class="narrow center-box record">
            {(total > 0).then(|| view! { <p class="lead">{t!("You: {you} of {total} right. The model: {model} of {total}.", "Du: {you} von {total} richtig. Das Modell: {model} von {total}.", "Tu: {you} su {total} giuste. Il modello: {model} su {total}.")}</p> })}
            <h2>{t!("{hits} of {n} right.", "{hits} von {n} richtig.", "{hits} su {n} giuste.")}</h2>
            <p class="lead">{t!("What counts is the likeliest result. Always naming the home side would have been right {home} times.", "Gezählt wird der wahrscheinlichste Ausgang. Wer immer auf Heimsieg tippt, läge {home} Mal richtig.", "Conta l\u{2019}esito più probabile. Puntando sempre sulla squadra di casa: {home} giuste.")}</p>
            <h2>{pick("Do the percentages hold?", "Stimmen die Prozente?", "Le percentuali reggono?")}</h2>
            <p class="lead">{pick("What the model puts at 50% should happen every second time.", "Was das Modell bei 50% sieht, sollte jedes zweite Mal eintreffen.", "Ciò che il modello dà al 50% dovrebbe accadere una volta su due.")}</p>
            <table>
                <thead><tr><th scope="col">{pick("Stated", "Angabe", "Indicato")}</th><th aria-hidden="true"></th><th scope="col" class="num">{pick("Came true", "Eingetroffen", "Avverato")}</th><th scope="col" class="num">{pick("Cases", "Fälle", "Casi")}</th></tr></thead>
                <tbody>{groups}</tbody>
            </table>
            <p class="keys" aria-hidden="true"><span><i></i>{pick("came true", "eingetroffen", "avverato")}</span><span class="tick"><i></i>{pick("stated", "angegeben", "indicato")}</span></p>
            <h2>{pick("Furthest off.", "Am weitesten daneben.", "Gli errori più grandi.")}</h2>
            <table>
                <thead><tr><th scope="col">{pick("Game", "Spiel", "Partita")}</th><th scope="col" class="num">{pick("Chance of this result", "Chance für diesen Ausgang", "Probabilità di questo esito")}</th></tr></thead>
                <tbody>{misses}</tbody>
            </table>
            <p class="fine">{t!("Every call uses only results from before the game. Games before {since} were worked out later; since then the forecast shown here before the game counts. ", "Jede Prognose nutzt nur Ergebnisse von vor dem Spiel. Spiele vor dem {since} haben wir nachträglich berechnet, seither zählt die Prognose, die vor dem Spiel hier stand. ", "Ogni previsione usa solo i risultati precedenti. Le partite prima del {since} sono state calcolate dopo; da allora conta la previsione pubblicata qui prima della partita. ")}<a class="link" href=to("method", "")>{pick("Method", "Methode", "Metodo")}</a></p>
        </div>
    }.into_any()
}

#[component]
pub fn ForecastPage(tab: String) -> impl IntoView {
    let tabs = vec![("table", pick("Table", "Tabelle", "Classifica")), ("play", pick("Play yourself", "Selbst spielen", "Gioca tu")), ("history", pick("History", "Verlauf", "Andamento")), ("record", pick("Record", "Bilanz", "Bilancio"))];
    let first = tabs.iter().find(|t| t.0 == tab).map_or("table", |t| t.0);
    let shown = RwSignal::new(first);
    let mut race: Vec<&'static str> = ids().collect();
    race.sort_by(|a, b| now(b).title.total_cmp(&now(a).title));
    let (club, chance, title) = (name(race[0]), percent(now(race[0]).title), the_title());
    view! {
        <header class="wrap opening">
            <h1 tabindex="-1">{t!("{club}: {chance} for the title.", "{club}: {chance} für den Titel.", "{club}: {chance} di vincere {title}.")}</h1>
            <Choice label=pick("View", "Ansicht", "Vista") options=tabs value=shown on_pick=move |v| { shown.set(v); replace(&to("forecast", v)); }/>
        </header>
        <section class="wrap">{move || match shown.get() {
            "play" => view! { <p class="lead center">{pick("Pick the winners. Your browser then plays the season 10,000 times.", "Tippe die Sieger. Dein Browser spielt die Saison dann 10\u{2019}000 Mal durch.", "Scegli chi vince. Il tuo browser gioca poi la stagione 10.000 volte.")}</p><WhatIf/> }.into_any(),
            "history" => view! { <History/> }.into_any(),
            "record" => view! { <Record/> }.into_any(),
            _ => view! { <FinalTable/> }.into_any(),
        }}</section>
    }
}
