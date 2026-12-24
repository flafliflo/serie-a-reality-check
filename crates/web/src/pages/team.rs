use super::Missing;
use crate::browser::Share;
use crate::analysis::{Finding, strengths, targets, weaknesses};
use crate::clips::ClubFilms;
use crate::chart::{LineChart, Look, Series};
use crate::data::{db, diff, latest, name, now, perf, rank_now, remaining, rules, site, table, team};
use crate::eleven::{Lineup, lineup_note};
use crate::film::GoalFilm;
use crate::fmt::{num, ordinal, percent, place, signed};
use crate::i18n::{pick, title_word};
use crate::parts::{Choice, Crest, Diff, Outlook};
use crate::router::href;
use crate::t;
use crate::words::{advice, club_name, conceded, deal, metric, metric_value, paid, roles_for};
use leptos::prelude::*;

/// League and id of the club the visitor chose.
pub(super) fn favourite() -> Option<(String, String)> {
    let value = crate::i18n::storage()?.get_item("club").ok()??;
    serde_json::from_str(&value).ok()
}

#[component]
fn MyClub(id: &'static str) -> impl IntoView {
    let league = rules().id;
    let chosen = RwSignal::new(favourite().is_some_and(|(l, c)| l == league && c == id));
    let toggle = move |_| {
        let Some(s) = crate::i18n::storage() else { return };
        let stored = if chosen.get_untracked() { s.remove_item("club") } else { s.set_item("club", &serde_json::json!([league, id]).to_string()) };
        if stored.is_ok() {
            chosen.update(|c| *c = !*c);
        }
    };
    view! { <button type="button" class="link" aria-pressed=move || chosen.get().to_string() on:click=toggle>
        <span aria-hidden="true">{move || chosen.get().then_some("✓ ")}</span>{pick("My club", "Mein Klub", "La mia squadra")}
    </button> }
}

#[component]
fn Overview(id: &'static str) -> impl IntoView {
    let actual: Vec<f64> = (0..=latest()).map(|k| table(k).iter().find(|r| r.id == id).map_or(0., |r| f64::from(r.points))).collect();
    let predicted = actual.iter().enumerate().map(|(k, p)| p - crate::data::diff_at(id, k)).collect();
    let t = now(id);
    let next = remaining(id);
    view! {
        <dl class="facts four">
            <div><dd>{percent(t.title)}</dd><dt>{title_word()}</dt></div>
            <div><dd>{percent(t.top4)}</dd><dt>{pick("Top four", "Top 4", "Prime 4")}</dt></div>
            <div><dd>{percent(t.europe())}</dd><dt>{pick("Europe", "Europa", "Europa")}</dt></div>
            <div><dd>{percent(t.relegation)}</dd><dt>{pick("Relegation", "Abstieg", "Retrocessione")}</dt></div>
        </dl>
        <h2>{pick("Points", "Punkte", "Punti")}</h2>
        <LineChart label=pick("Points against the prediction", "Punkte im Vergleich zur Prognose", "Punti rispetto alla previsione") format=|n| num(n, 0) series=vec![
            Series { name: pick("Predicted", "Erwartet", "Previsti").into(), values: predicted, look: Look::Dashed },
            Series { name: pick("Actual", "Wirklich", "Reali").into(), values: actual, look: Look::Strong },
        ]/>
        <crate::live::ClubFigures id=id/>
        {(!next.is_empty()).then(|| view! {
            <h2>{pick("Next games", "Nächste Spiele", "Prossime partite")}</h2>
            <div class="cards">{next.into_iter().take(3).map(|m| view! { <Outlook id=&m.id/> }).collect_view()}</div>
            <a class="link file" data-file href=format!("{}calendar/{}/{}/{}.ics", model::address::BASE, crate::i18n::code(crate::i18n::lang()), rules().id, crate::data::slugs().map_or(id, |s| s.of(id)))>{pick("Add to calendar", "In den Kalender", "Aggiungi al calendario")}</a>
        })}
        <ClubFilms id=id/>
    }
}

fn finding(id: &'static str, f: Finding, weak: bool) -> impl IntoView {
    let (value, league, rank) = (metric_value(f.metric, f.value), metric_value(f.metric, f.league), ordinal(f.rank));
    let star = db().profiles[id].star.clone();
    let names = if weak { targets(id, roles_for(f.metric)) } else { vec![] };
    let head = view! { <strong>{metric(f.metric)}</strong><span class="rank">{let all = rules().clubs; t!("{rank} of {all}", "{rank} von {all}", "{rank} su {all}")}</span> };
    let numbers = t!("{value}, league average {league}.", "{value}, Ligaschnitt {league}.", "{value}, media {league}.");
    if !weak {
        return view! { <li class="above"><div>{head}</div><p>{numbers}</p></li> }.into_any();
    }
    view! {
        <li class="below"><details>
            <summary>{head}</summary>
            <p>{numbers}</p>
            <p class="idea">{advice(f.metric, &star)}</p>
            {(!names.is_empty()).then(|| view! { <p class="fits">{pick("Would fit by the numbers:", "Passt laut Zahlen:", "Profili giusti, numeri alla mano:")}{names.into_iter().map(|(p, c)| view! { <a href=href("player", &p.id)><Crest id=p.team.clone()/>{p.name.clone()}" "<small>{percent(c)}</small></a> }).collect_view()}</p> })}
        </details></li>
    }.into_any()
}

#[component]
fn Style(id: &'static str) -> impl IntoView {
    let p = &db().profiles[id];
    let top = p.scored_by.iter().chain(&p.conceded_by).copied().max().unwrap_or(1).max(1);
    let bar = move |n: u32, class: &'static str| view! { <i class=class style=format!("height:{:.0}%", f64::from(n) / f64::from(top) * 100.)><b>{n}</b></i> };
    let (weak, strong) = (weaknesses(id), strengths(id));
    view! {
        <GoalFilm id=id/>
        <div class="two">
            <section><h2>{pick("Weak spots", "Schwachstellen", "Punti deboli")}</h2>
                {if weak.is_empty() { view! { <p class="soft">{pick("None stands out.", "Keine fällt auf.", "Niente di particolare.")}</p> }.into_any() } else { view! { <ul class="findings">{weak.into_iter().map(|f| finding(id, f, true)).collect_view()}</ul> }.into_any() }}
            </section>
            <section><h2>{pick("Strengths", "Stärken", "Punti di forza")}</h2>
                {if strong.is_empty() { view! { <p class="soft">{pick("None stands out.", "Keine fällt auf.", "Niente di particolare.")}</p> }.into_any() } else { view! { <ul class="findings">{strong.into_iter().map(|f| finding(id, f, false)).collect_view()}</ul> }.into_any() }}
            </section>
        </div>
        <h2>{pick("When the goals fall", "Wann die Tore fallen", "Quando arrivano i gol")}</h2>
        <div class="quarters" role="img" aria-label=pick("Goals scored and conceded by quarter hour", "Tore und Gegentore nach Viertelstunde", "Gol segnati e subiti per quarto d\u{2019}ora")>
            {(0..6).map(|q| view! { <div><span>{bar(p.scored_by[q], "above")}{bar(p.conceded_by[q], "below")}</span><small>{format!("{}\u{2013}{}\u{2032}", q * 15 + 1, q * 15 + 15)}</small></div> }).collect_view()}
        </div>
        <p class="keys"><span class="above"><i></i>{pick("scored", "erzielt", "segnati")}</span><span class="below"><i></i>{pick("conceded", "kassiert", "subiti")}</span></p>
        <p class="fine">{pick("Ten measures compared with the other clubs. The ideas are general football logic, and after so few games some differences are chance.", "Zehn Werte im Vergleich mit den anderen Klubs. Die Vorschläge sind allgemeine Fussballlogik. Nach so wenigen Spielen ist manches Zufall.", "Dieci valori confrontati con gli altri club. Le idee seguono la logica generale del calcio, e dopo così poche partite alcune differenze sono casuali.")}</p>
    }
}

#[component]
fn Squad(id: &'static str) -> impl IntoView {
    super::person::warm();
    let mut squad: Vec<_> = db().index.squad(id).iter().copied().filter(|p| !p.left && p.apps.is_none_or(|n| n > 0)).collect();
    squad.sort_by_key(|p| (std::cmp::Reverse((p.goals, p.apps)), &p.name));
    let moves = move |way: &'static str| {
        let mut v: Vec<_> = db().index.deals(id).iter().copied().filter(|m| m.direction == way).collect();
        v.sort_by(|a, b| paid(b).unwrap_or(-1.).total_cmp(&paid(a).unwrap_or(-1.)).then(b.player.is_some().cmp(&a.player.is_some())));
        v.into_iter().take(10).map(|m| view! { <li>{match &m.player { Some(p) => view! { <a href=href("player", p)>{m.name.clone()}</a> }.into_any(), None => view! { <span>{m.name.clone()}</span> }.into_any() }}<small>{club_name(m.club.as_deref())}", "{deal(m)}</small></li> }).collect_view()
    };
    view! {
        <Lineup id=id/>
        <p class="fine center">{lineup_note()}</p>
        <h2>{pick("Squad", "Kader", "Rosa")}</h2>
        <table>
            <thead><tr><th scope="col">{pick("Player", "Spieler", "Giocatore")}</th><th scope="col" class="num">{pick("Games", "Spiele", "Partite")}</th><th scope="col" class="num">{pick("Goals", "Tore", "Gol")}</th><th scope="col" class="num">{pick("vs predicted", "zur Prognose", "vs previsti")}</th></tr></thead>
            <tbody>{squad.into_iter().map(|p| view! {
                <tr><th scope="row"><a href=href("player", &p.id)>{p.name.clone()}</a></th><td class="num">{p.apps.map_or("\u{2013}".into(), |n| n.to_string())}</td>
                <td class="num">{if p.position.as_deref() == Some("GK") { view! { <small>{conceded(p)}</small> }.into_any() } else { view! { {p.goals} }.into_any() }}</td>
                <td class="num">{match diff(p) { Some(d) => view! { <Diff value=d/> }.into_any(), None => view! { "\u{2013}" }.into_any() }}</td></tr>
            }).collect_view()}</tbody>
        </table>
        {(!site().transfers.is_empty()).then(|| view! { <details class="more-block"><summary>{pick("Arrivals and departures", "Zugänge und Abgänge", "Arrivi e partenze")}</summary>
            <div class="two"><div><h3>{pick("Arrivals", "Zugänge", "Arrivi")}</h3><ul class="moves">{moves("in")}</ul></div><div><h3>{pick("Departures", "Abgänge", "Partenze")}</h3><ul class="moves">{moves("out")}</ul></div></div>
        </details> })}
    }
}

#[component]
pub fn TeamPage(id: String) -> impl IntoView {
    let Some(club) = team(&id) else { return view! { <Missing/> }.into_any() };
    let id = club.id.as_str();
    let p = perf(id);
    let (then, today, points, extra) = (p.preseason_rank, place(rank_now(id)), p.points, signed(p.diff, 0));
    let tab = RwSignal::new("overview");
    view! {
        <header class="wrap opening">
            <Crest id=id large=true/>
            <h1 tabindex="-1">{name(id)}</h1>
            <p class="lead">{t!("Predicted in place {then}, now {today}. {points} points, {extra} against the prediction.", "Erwartet auf Platz {then}, jetzt {today}. {points} Punkte, {extra} zur Prognose.", "Previsto al {then}º posto, ora {today}. {points} punti, {extra} rispetto alla previsione.")}</p>
            <div class="actions"><MyClub id=id/><Share title=name(id)/></div>
            <Choice label=pick("View", "Ansicht", "Vista") options=vec![("overview", pick("Overview", "Überblick", "Panoramica")), ("style", pick("Goals and style", "Tore und Stil", "Gol e stile")), ("squad", pick("Line-up", "Aufstellung", "Formazione"))] value=tab on_pick=move |v| tab.set(v)/>
        </header>
        {super::notable::club(id)}
        <section class="wrap narrow tab">{move || match tab.get() {
            "style" => view! { <Style id=id/> }.into_any(),
            "squad" => view! { <Squad id=id/> }.into_any(),
            _ => view! { <Overview id=id/> }.into_any(),
        }}</section>
    }.into_any()
}
