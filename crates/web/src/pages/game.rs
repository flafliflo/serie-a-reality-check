use super::Missing;
use super::match_stage::MatchStage;
use crate::browser::Share;
use crate::analysis::{game_goals, weaknesses};
use crate::buzz::{rate, reason};
use crate::clips::{GoalClip, WatchGoal};
use crate::data::{db, fixture, game, name, remaining, rules};
use crate::eleven::{Lineup, lineup_note};
use crate::fmt::{day, matchday, percent};
use crate::i18n::pick;
use crate::live::{Duels, LiveNow, clock};
use crate::matchup::{Outcome, Venue, matchup};
use crate::parts::{Choice, ClubLink, Crest, Outlook, chances};
use crate::router::duel;
use crate::showdown::Meetings;
use crate::t;
use crate::words::metric;
use leptos::prelude::*;
use model::record::{given, right};
use model::site::{GoalKind, SiteMatch};

/// What the model said before the game, next to what happened.
fn verdict(m: &'static SiteMatch) -> Option<impl IntoView> {
    let (before, came) = (m.before?, percent(given(m)?));
    let best = before.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).map_or(0, |b| b.0);
    let (other, p) = (match best {
        1 => pick("a draw", "Unentschieden", "il pareggio").to_string(),
        k => { let club = name(if k == 0 { &m.home } else { &m.away }); t!("a win for {club}", "Sieg {club}", "la vittoria di {club}") }
    }, percent(before[best]));
    let text = if right(m)? {
        t!("The model gave this result {came}. It was the likeliest one.", "Diesen Ausgang sah das Modell bei {came}. Er war der wahrscheinlichste.", "Il modello dava a questo esito il {came}. Era il più probabile.")
    } else {
        t!("The model gave this result {came}. It held {other} likelier, at {p}.", "Diesen Ausgang sah das Modell bei {came}. Wahrscheinlicher war {other} mit {p}.", "Il modello dava a questo esito il {came}. Riteneva più probabile {other}, al {p}.")
    };
    Some(view! {
        <h2>{pick("Forecast and result", "Prognose und Ergebnis", "Previsione e risultato")}</h2>
        <div class="outlook">{chances(&m.home, &m.away, before)}</div>
        <p class="soft">{text}</p>
    })
}

#[component]
fn Played(m: &'static SiteMatch) -> impl IntoView {
    let goals = game_goals(m, &m.home).into_iter();
    let rating = rate(m);
    let open = RwSignal::new(None::<usize>);
    view! {
        <section class="wrap opening"><div class="narrow">
            <p class="soft">{matchday(m.matchday)}", "{day(&m.date)}</p>
            <div class="actions"><Share title=format!("{} – {}", name(&m.home), name(&m.away))/></div>
            {verdict(m)}
            <h2>{pick("Goals","Tore","Gol")}</h2>
            {m.goals.is_empty().then(||if m.score==Some((0,0)){pick("No goals.","Keine Tore.","Nessun gol.")}else{pick("Scorers unavailable.","Torschützen fehlen.","Marcatori non disponibili.")})}
            <ol class="flight-goals">{goals.enumerate().map(|(i, g)|{
                let film = m.video.as_deref().zip(g.goal.clip);
                let shown = Signal::derive(move || open.get() == Some(i));
                let title = { let (who, minute) = (&g.goal.player, &g.goal.minute); t!("{who}, minute {minute}", "{who}, Minute {minute}", "{who}, minuto {minute}") };
                let label = { let title = &title; t!("Watch the goal: {title}", "Tor ansehen: {title}", "Guarda il gol: {title}") };
                let kind = match g.goal.kind {
                    GoalKind::Goal => "", GoalKind::Penalty => pick("Penalty", "Penalty", "Rigore"),
                    GoalKind::Own => pick("Own goal", "Eigentor", "Autogol"),
                };
                let id = if g.ours { &m.home } else { &m.away };
                view!{<li class:flight-away=!g.ours><span class="flight-scorer"><Crest id=id.clone()/><span class="sr">{name(id)}" "</span><span>{g.goal.player.clone()}<small>{kind}</small></span></span>
                    <span class="flight-minute">{g.goal.minute.clone()}"′"<b>{format!("{} – {}",g.us,g.them)}</b></span>
                    {film.map(|_| view! { <WatchGoal open=shown label=label on_press=move || open.update(|o| *o = if *o == Some(i) { None } else { Some(i) })/> })}
                    {film.map(|(video, clip)| view! { <Show when=move || shown.get()><GoalClip video clip=Some(clip) title=title.clone()/></Show> })}</li>}
            }).collect_view()}</ol>
            {(!m.figures.is_empty()).then(||view!{<h2>{pick("Statistics","Statistik","Statistiche")}</h2><Duels figures=m.figures.clone()/>})}
            {rating.map(|r|view!{<h3>{pick("Match rating","Spielnote","Voto partita")}" · "{crate::fmt::num(r.score,1)}" / 10"</h3>
                <p class="soft">{r.reasons.iter().map(reason).collect::<Vec<_>>().join(" · ")}</p>})}
            <h2>{pick("Earlier meetings","Bisherige Duelle","Precedenti")}</h2>
            <Meetings a=&m.home b=&m.away before=m.date.as_str()/>
        </div></section>
    }
}

#[component]
pub fn GamePage(id: String) -> impl IntoView {
    let Some(m) = game(&id) else { return view! { <Missing/> }.into_any() };
    if m.score.is_some() { return view! { <MatchStage m/><Played m/> }.into_any() }
    let sides = [(m.home.as_str(), m.away.as_str(), Venue::Home), (m.away.as_str(), m.home.as_str(), Venue::Away)];
    let tab = RwSignal::new("lineups");
    let likely = fixture(&id).and_then(|f| f.top_scores.first()).map(|&(x, y, p)| {
        let p = percent(p);
        t!("Likeliest score {x}\u{2013}{y}, at {p}.", "Wahrscheinlichstes Ergebnis {x}:{y}, mit {p}.", "Risultato più probabile: {x}-{y} ({p}).")
    });
    view! {
        <MatchStage m/>
        <LiveNow m/>
        <header class="wrap opening">
            <p class="soft">{matchday(m.matchday)}", "{day(&m.date)}{m.kickoff.as_deref().map(|k| format!(", {}", clock(k)))}</p>
            <div class="narrow-box"><Outlook id=&m.id plain=true/></div>
            {likely.map(|text| view! { <p class="fine">{text}</p> })}
            <div class="actions"><Share title=format!("{} – {}", name(&m.home), name(&m.away))/></div>
            <Choice label=pick("View", "Ansicht", "Vista") options=vec![("lineups", pick("Line-ups", "Aufstellungen", "Formazioni")), ("keys", pick("How to win", "So geht der Sieg", "Come si vince")), ("past", pick("Past games", "Bisherige Duelle", "Precedenti"))] value=tab on_pick=move |v| tab.set(v)/>
        </header>
        <section class="wrap">{move || if tab.get() == "lineups" {
            view! { <div class="two">{sides.map(|(t, _, _)| view! { <div><h2 class="center"><ClubLink id=t/></h2><Lineup id=t coming=remaining(t).first().is_some_and(|n| n.id == m.id)/></div> }).collect_view()}</div><p class="fine center">{lineup_note()}</p> }.into_any()
        } else if tab.get() == "past" {
            view! { <div class="narrow center-box"><Meetings a=&m.home b=&m.away/><p class="fine center">{let league = rules().name; t!("{league} games since 2021.", "Spiele in der {league} seit 2021.", "Partite di {league} dal 2021.")}</p></div> }.into_any()
        } else {
            view! { <div class="two">{sides.map(|(t, rival, venue)| {
                let mut threats: Vec<_> = db().index.squad(t).iter().copied().filter(|p| !p.left && p.apps.unwrap_or(0) >= 5).map(|p| (p, matchup(p, rival, venue))).filter(|x| matches!(x.1.outcome, Outcome::Goals { .. })).collect();
                threats.sort_by(|a, b| b.1.chance.total_cmp(&a.1.chance));
                let weak = weaknesses(rival);
                let them = name(rival);
                view! { <div>
                    <h2><ClubLink id=t/></h2>
                    <p class="soft">{if weak.is_empty() { t!("{them} have no clear weak spot.", "{them} hat keine klare Schwachstelle.", "{them}: nessun punto debole chiaro.") } else { t!("Where {them} are weak", "Wo {them} schwach ist", "Dove soffre {them}") }}</p>
                    <ul class="chips">{weak.into_iter().map(|f| view! { <li>{metric(f.metric)}</li> }).collect_view()}</ul>
                    <h3>{pick("Most likely to score", "Höchste Torchance", "Più probabile che segni")}</h3>
                    <ol class="odds">{threats.into_iter().take(5).map(|(p, x)| view! { <li><a href=duel(&p.id, rival, venue.code())><Crest id=p.team.clone()/><span class="name">{p.name.clone()}</span><span class="lane" aria-hidden="true"><i style=format!("width:{:.1}%", x.chance * 100.)></i></span><span class="num">{percent(x.chance)}</span></a></li> }).collect_view()}</ol>
                </div> }
            }).collect_view()}</div> }.into_any()
        }}</section>
    }.into_any()
}
