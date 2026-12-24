use crate::analysis::by_performance;
use crate::browser::flip;
use crate::data::{by_diff, diff, diff_at, fc, latest, name, perf, rank_now, table};
use crate::fmt::{day, num, place, signed, tone};
use crate::i18n::pick;
use crate::parts::{Choice, ClubLink, Crest, Diff};
use crate::replay::Replay;
use crate::router::href;
use crate::t;
use leptos::html::Ul;
use leptos::prelude::*;

/// The table of today, in the usual columns and next to the prediction.
#[component]
fn Standings() -> impl IntoView {
    let k = latest();
    // Short heading and what it stands for. A phone has no room for the ones marked "wide".
    let heads = [
        ("", pick("Pl", "Sp", "G"), pick("Played", "Spiele", "Giocate")),
        ("wide", pick("W", "S", "V"), pick("Won", "Siege", "Vinte")),
        ("wide", pick("D", "U", "N"), pick("Drawn", "Unentschieden", "Pareggiate")),
        ("wide", pick("L", "N", "P"), pick("Lost", "Niederlagen", "Perse")),
        ("wide", pick("Goals", "Tore", "Gol"), pick("Goals", "Tore", "Gol")),
        ("", pick("GD", "TD", "DR"), pick("Goal difference", "Tordifferenz", "Differenza reti")),
        ("", pick("Pts", "Pkt.", "Pt"), pick("Points", "Punkte", "Punti")),
        ("", "+/\u{2212}", pick("Points against the prediction", "Punkte zur Prognose", "Punti rispetto alla previsione")),
    ];
    let rows = table(k).iter().enumerate().map(|(i, r)| view! {
        <tr>
            <td class="num soft">{i + 1}</td>
            <th scope="row"><ClubLink id=r.id/></th>
            <td class="num">{r.played()}</td>
            <td class="num wide">{r.wins}</td><td class="num wide">{r.draws}</td><td class="num wide">{r.losses}</td>
            <td class="num wide">{r.gf}":"{r.ga}</td>
            <td class="num">{signed(f64::from(r.gf) - f64::from(r.ga), 0)}</td>
            <td class="num strong">{r.points}</td>
            <td class="num"><Diff value=diff_at(r.id, k) digits=0/></td>
        </tr>
    }).collect_view();
    view! {
        <section class="wrap narrow standings">
            <table>
                <caption>{t!("After {k} matchdays. The last column: points against the prediction.", "Nach {k} Spieltagen. Letzte Spalte: Punkte zur Prognose.", "Dopo {k} giornate. Ultima colonna: punti rispetto alla previsione.")}</caption>
                <thead><tr>
                    <th scope="col" class="num"><span class="sr">{pick("Place", "Platz", "Posizione")}</span></th>
                    <th scope="col">{pick("Club", "Klub", "Club")}</th>
                    {heads.map(|(class, short, full)| view! { <th scope="col" class=format!("num {class}")><abbr title=full aria-hidden="true">{short}</abbr><span class="sr">{full}</span></th> }).collect_view()}
                </tr></thead>
                <tbody>{rows}</tbody>
            </table>
        </section>
    }
}

/// Clubs or players furthest from their prediction, as bars to both sides.
#[component]
fn Surprises() -> impl IntoView {
    let what = RwSignal::new("clubs");
    let all = RwSignal::new(false);
    let list = NodeRef::<Ul>::new();
    let rows = move || {
        let items: Vec<(&'static str, &'static str, String, String, f64)> = if what.get() == "clubs" {
            by_performance().into_iter().map(|id| {
                let p = perf(id);
                let (n, e) = (p.points, num(p.expected_points, 0));
                (id, id, name(id), t!("{n} points, {e} predicted", "{n} Punkte, erwartet {e}", "{n} punti, previsti {e}"), p.diff)
            }).collect()
        } else {
            by_diff().into_iter().filter_map(|p| {
                let r = p.projection.rates.as_ref()?;
                let (n, e) = (p.goals.unwrap_or(0), num(r.expected_goals, 1));
                Some((p.id.as_str(), p.team.as_str(), p.name.clone(), t!("{n} goals, {e} predicted", "{n} Tore, erwartet {e}", "{n} gol, previsti {e}"), diff(p)?))
            }).collect()
        };
        let n = items.len();
        let most = items.iter().map(|i| i.4.abs()).fold(1., f64::max);
        let keep = if all.get() { 20 } else { 5 };
        let page = if what.get() == "clubs" { "team" } else { "player" };
        let digits = usize::from(page == "player");
        items.into_iter().enumerate().filter(|(i, _)| *i < keep || *i >= n - keep.min(n / 2)).map(|(i, (id, club, title, sub, d))| {
            let size = d.abs() / most * 50.;
            view! {
                <li data-key=id class:gap=!all.get() && i + keep == n>
                    <a href=href(page, id)><Crest id=club/><span class="name">{title}<small>{sub}</small></span>
                    <span class="scale" aria-hidden="true"><i class=tone(d, 0.5) style=format!("width:{size:.1}%;{}:50%", if d >= 0. { "left" } else { "right" })></i></span>
                    <span class=format!("num diff {}", tone(d, 0.5))>{signed(d, digits)}</span></a>
                </li>
            }
        }).collect_view()
    };
    view! {
        <section class="band">
            <div class="wrap narrow">
                <h2>{pick("Above and below.", "Darüber und darunter.", "Sopra e sotto.")}</h2>
                <Choice label=pick("Show", "Anzeigen", "Mostra") options=vec![("clubs", pick("Clubs", "Klubs", "Club")), ("players", pick("Players", "Spieler", "Giocatori"))] value=what on_pick=move |v| { what.set(v); all.set(false); }/>
                <ul class="surprises" node_ref=list>{rows}</ul>
                <button type="button" class="link" hidden=move || all.get() on:click=move |_| flip(list.get_untracked().map(|l| (*l).clone().into()), move || all.set(true))>{pick("Show more", "Mehr anzeigen", "Mostra altro")}</button>
            </div>
        </section>
    }
}

#[component]
pub fn SeasonPage() -> impl IntoView {
    let best = by_performance()[0];
    let (club, then, today) = (name(best), perf(best).preseason_rank, place(rank_now(best)));
    view! {
        <header class="wrap opening">
            <h1 tabindex="-1">{pick("The season against the prediction.", "Die Saison gegen die Prognose.", "La stagione contro la previsione.")}</h1>
            <p class="lead">{t!("Expected before the season: {club} in place {then}. Now they are {today}.", "Vor der Saison erwartet: {club} auf Platz {then}. Jetzt steht der Klub {today}.", "Atteso prima del via: {club} al {then}º posto. Ora è {today}.")}</p>
            {fc().preseason.reconstructed.then(|| { let cutoff = day(&fc().preseason.cutoff); view! { <p class="fine">{t!("Worked out later, using only games before {cutoff}.", "Nachträglich berechnet, nur mit Spielen vor dem {cutoff}.", "Calcolato in seguito, solo con partite prima del {cutoff}.")}</p> } })}
        </header>
        <Standings/>
        <Replay/>
        <Surprises/>
    }
}
